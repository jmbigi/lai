//! Confinamiento de escritura con Landlock aplicado al proceso **hijo** (L3).
//!
//! El `PolicyEngine` valida rutas en Rust, pero un comando de shell arbitrario
//! puede escribir donde quiera. Landlock es la capa del sistema operativo: se
//! instala en el hijo, justo antes del `exec`, y el kernel niega las escrituras
//! fuera de las rutas permitidas aunque el comando intente `../` o un symlink.
//!
//! Diseño:
//! - Solo se *gestionan* los derechos de escritura (crear, borrar, renombrar,
//!   truncar). Leer y ejecutar no se restringen, para no romper compiladores.
//! - Se aplica en `pre_exec`, así el proceso del agente nunca queda restringido.
//! - Si el kernel no soporta Landlock, `new()` devuelve `Ok(None)` y el llamador
//!   decide (con `LAI_REQUIRE_LANDLOCK=1` se falla cerrado).
//! - Activación: `LAI_LANDLOCK=1`. Rutas extra: `LAI_LANDLOCK_EXTRA_WRITE`
//!   (separadas por `:`), pensadas para cachés de toolchain (`~/.cargo`, etc.).

#![cfg(target_os = "linux")]

use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_long, c_uint};
use std::path::{Path, PathBuf};

const SYS_LANDLOCK_CREATE_RULESET: c_long = 444;
const SYS_LANDLOCK_ADD_RULE: c_long = 445;
const SYS_LANDLOCK_RESTRICT_SELF: c_long = 446;

const LANDLOCK_CREATE_RULESET_VERSION: c_uint = 1;
const LANDLOCK_RULE_PATH_BENEATH: c_int = 1;

const ACCESS_FS_WRITE_FILE: u64 = 1 << 1;
const ACCESS_FS_REMOVE_DIR: u64 = 1 << 4;
const ACCESS_FS_REMOVE_FILE: u64 = 1 << 5;
const ACCESS_FS_MAKE_CHAR: u64 = 1 << 6;
const ACCESS_FS_MAKE_DIR: u64 = 1 << 7;
const ACCESS_FS_MAKE_REG: u64 = 1 << 8;
const ACCESS_FS_MAKE_SOCK: u64 = 1 << 9;
const ACCESS_FS_MAKE_FIFO: u64 = 1 << 10;
const ACCESS_FS_MAKE_BLOCK: u64 = 1 << 11;
const ACCESS_FS_MAKE_SYM: u64 = 1 << 12;
const ACCESS_FS_REFER: u64 = 1 << 13; // ABI v2+
const ACCESS_FS_TRUNCATE: u64 = 1 << 14; // ABI v3+

#[repr(C)]
struct RulesetAttr {
    handled_access_fs: u64,
}

#[repr(C, packed)]
struct PathBeneathAttr {
    allowed_access: u64,
    parent_fd: i32,
}

/// ABI de Landlock soportada por este kernel, si la hay.
///
/// Es la comprobación **real** que pide el plan: `uname` no basta, porque un
/// kernel puede incluir el módulo sin exponer la syscall. `None` significa que
/// no hay soporte (o que la llamada falló).
pub fn supported_abi() -> Option<i32> {
    abi_version()
}

fn abi_version() -> Option<i32> {
    let res = unsafe {
        libc::syscall(
            SYS_LANDLOCK_CREATE_RULESET,
            std::ptr::null::<RulesetAttr>(),
            0usize,
            LANDLOCK_CREATE_RULESET_VERSION,
        )
    };
    if res < 0 {
        None
    } else {
        Some(res as i32)
    }
}

/// Máscara de derechos de escritura soportados por la ABI detectada.
fn write_mask(abi: i32) -> u64 {
    let mut mask = ACCESS_FS_WRITE_FILE
        | ACCESS_FS_REMOVE_DIR
        | ACCESS_FS_REMOVE_FILE
        | ACCESS_FS_MAKE_CHAR
        | ACCESS_FS_MAKE_DIR
        | ACCESS_FS_MAKE_REG
        | ACCESS_FS_MAKE_SOCK
        | ACCESS_FS_MAKE_FIFO
        | ACCESS_FS_MAKE_BLOCK
        | ACCESS_FS_MAKE_SYM;
    if abi >= 2 {
        mask |= ACCESS_FS_REFER;
    }
    if abi >= 3 {
        mask |= ACCESS_FS_TRUNCATE;
    }
    mask
}

fn open_path(path: &Path) -> Option<c_int> {
    let c = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let fd = unsafe { libc::open(c.as_ptr() as *const c_char, libc::O_PATH | libc::O_CLOEXEC) };
    if fd < 0 {
        None
    } else {
        Some(fd)
    }
}

/// Reglas de escritura preparadas en el padre y aplicables en el hijo.
pub struct WriteConfiner {
    ruleset_fd: c_int,
    /// FDs de los directorios usados para las reglas; deben seguir abiertos
    /// hasta que el hijo las aplique (se cierran en `Drop`).
    _path_fds: Vec<c_int>,
    allowed: Vec<PathBuf>,
}

impl WriteConfiner {
    /// Construye el ruleset. Devuelve `Ok(None)` si Landlock no está disponible.
    ///
    /// Siempre se permite escribir en `allowed` y en el directorio temporal.
    pub fn new(allowed: &[PathBuf]) -> std::io::Result<Option<Self>> {
        let Some(abi) = abi_version() else {
            return Ok(None);
        };
        let mask = write_mask(abi);

        let attr = RulesetAttr {
            handled_access_fs: mask,
        };
        let ruleset_fd = unsafe {
            libc::syscall(
                SYS_LANDLOCK_CREATE_RULESET,
                &attr as *const RulesetAttr,
                std::mem::size_of::<RulesetAttr>(),
                0u32,
            )
        };
        if ruleset_fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let ruleset_fd = ruleset_fd as c_int;

        // Rutas donde se permite escribir: las pedidas, el temporal y /dev/null.
        let mut paths: Vec<PathBuf> = allowed.to_vec();
        paths.push(std::env::temp_dir());
        paths.push(PathBuf::from("/dev/null"));
        paths.extend(extra_write_paths());
        paths.sort();
        paths.dedup();

        let mut path_fds = Vec::new();
        let mut granted = Vec::new();
        for path in paths {
            let Some(fd) = open_path(&path) else {
                // Una ruta inexistente se ignora; no se inventa permiso.
                continue;
            };
            // Un archivo (p. ej. /dev/null) solo admite derechos de archivo:
            // pedir MAKE_* sobre un no-directorio devuelve EINVAL.
            let is_dir = std::fs::metadata(&path)
                .map(|m| m.is_dir())
                .unwrap_or(false);
            let allowed_access = if is_dir {
                mask
            } else {
                mask & (ACCESS_FS_WRITE_FILE | ACCESS_FS_TRUNCATE)
            };
            let rule = PathBeneathAttr {
                allowed_access,
                parent_fd: fd,
            };
            let rc = unsafe {
                libc::syscall(
                    SYS_LANDLOCK_ADD_RULE,
                    ruleset_fd,
                    LANDLOCK_RULE_PATH_BENEATH,
                    &rule as *const PathBeneathAttr,
                    0u32,
                )
            };
            if rc < 0 {
                let err = std::io::Error::last_os_error();
                for fd in &path_fds {
                    unsafe { libc::close(*fd) };
                }
                unsafe { libc::close(ruleset_fd) };
                return Err(err);
            }
            path_fds.push(fd);
            granted.push(path);
        }

        Ok(Some(Self {
            ruleset_fd,
            _path_fds: path_fds,
            allowed: granted,
        }))
    }

    pub fn allowed_paths(&self) -> &[PathBuf] {
        &self.allowed
    }

    /// Aplica la restricción al proceso actual. Pensado para `pre_exec`.
    ///
    /// # Safety
    /// Solo debe llamarse en el hijo tras `fork`, antes de `exec`: la operación
    /// no es reversible y afecta a todo el proceso.
    pub unsafe fn apply_now(&self) -> std::io::Result<()> {
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let rc = libc::syscall(SYS_LANDLOCK_RESTRICT_SELF, self.ruleset_fd, 0u32);
        if rc < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    /// Adjunta el confinamiento a un `Command` para que se aplique en el hijo.
    pub fn attach(&self, command: &mut std::process::Command) -> std::io::Result<()> {
        use std::os::unix::process::CommandExt;
        // El ruleset se creó en el padre: el fd se hereda y sigue válido en el
        // hijo hasta `exec`. `pre_exec` corre después de `fork`.
        let fd = self.ruleset_fd;
        unsafe {
            command.pre_exec(move || {
                let confiner = WriteConfiner {
                    ruleset_fd: fd,
                    _path_fds: Vec::new(),
                    allowed: Vec::new(),
                };
                confiner.apply_now()
            });
        }
        Ok(())
    }
}

impl Drop for WriteConfiner {
    fn drop(&mut self) {
        for fd in &self._path_fds {
            unsafe { libc::close(*fd) };
        }
        if self.ruleset_fd >= 0 {
            unsafe { libc::close(self.ruleset_fd) };
        }
    }
}

/// Rutas extra declaradas por el operador (`:` separadas). No se inventan.
pub fn extra_write_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(list) = std::env::var("LAI_LANDLOCK_EXTRA_WRITE") {
        for part in list.split(':') {
            let part = part.trim();
            if !part.is_empty() {
                out.push(PathBuf::from(part));
            }
        }
    }
    out
}

/// ¿Se pidió el confinamiento? Por defecto no, para no romper flujos.
pub fn enabled_from_env() -> bool {
    crate::sandbox::env_flag("LAI_LANDLOCK")
}

/// ¿Es obligatorio? Con esto, si Landlock no está disponible se falla cerrado.
pub fn required_from_env() -> bool {
    crate::sandbox::env_flag("LAI_REQUIRE_LANDLOCK")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// Directorio fuera del temporal permitido (para probar el bloqueo).
    fn outside_dir() -> tempfile::TempDir {
        let base = std::env::var("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("/var/tmp"));
        tempfile::Builder::new()
            .prefix("lai-landlock-outside-")
            .tempdir_in(base)
            .unwrap()
    }

    #[test]
    fn abi_detection_returns_a_valid_version_or_none() {
        // Si hay Landlock, la ABI mínima es 1 (v1 introdujo la funcionalidad).
        // `None` es legítimo en kernels antiguos, pero no un valor absurdo.
        match abi_version() {
            Some(v) => assert!(v >= 1, "una ABI detectada debe ser >= 1, no {v}"),
            None => eprintln!("Landlock no disponible en este kernel"),
        }
    }

    #[test]
    fn write_mask_grows_with_abi() {
        assert_eq!(write_mask(1) & ACCESS_FS_REFER, 0);
        assert_ne!(write_mask(2) & ACCESS_FS_REFER, 0);
        assert_eq!(write_mask(2) & ACCESS_FS_TRUNCATE, 0);
        assert_ne!(write_mask(3) & ACCESS_FS_TRUNCATE, 0);
    }

    /// Requiere Landlock (Linux 5.13+). Se ejecuta con `--ignored`; en la
    /// suite normal aparece como `ignored`, nunca como `ok` sin haber probado
    /// nada. Si se pide explícitamente y Landlock falta, **falla**.
    #[test]
    #[ignore = "requiere Landlock (Linux 5.13+); ejecutar con --ignored"]
    fn confine_allows_workspace_and_denies_outside() {
        let inside = tempfile::TempDir::new().unwrap();
        let outside = outside_dir();
        let confiner = WriteConfiner::new(&[inside.path().to_path_buf()])
            .unwrap()
            .expect("Landlock debe estar disponible al ejecutar este test explícitamente");

        let ok_file = inside.path().join("ok.txt");
        let mut ok = Command::new("sh");
        ok.arg("-c").arg(format!("echo hi > {}", ok_file.display()));
        confiner.attach(&mut ok).unwrap();
        let status = ok.status().unwrap();
        assert!(
            status.success(),
            "escribir dentro del workspace debe funcionar"
        );
        assert!(ok_file.exists());

        let bad_file = outside.path().join("bad.txt");
        let mut bad = Command::new("sh");
        bad.arg("-c")
            .arg(format!("echo hi > {}", bad_file.display()));
        confiner.attach(&mut bad).unwrap();
        let status = bad.status().unwrap();
        assert!(
            !status.success(),
            "escribir fuera del workspace debe ser denegado por el kernel"
        );
        assert!(!bad_file.exists());
    }

    #[test]
    #[ignore = "requiere Landlock (Linux 5.13+); ejecutar con --ignored"]
    fn confine_blocks_symlink_escape() {
        let inside = tempfile::TempDir::new().unwrap();
        let outside = outside_dir();
        let confiner = WriteConfiner::new(&[inside.path().to_path_buf()])
            .unwrap()
            .expect("Landlock debe estar disponible al ejecutar este test explícitamente");
        let target = outside.path().join("target.txt");
        let link = inside.path().join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(format!("echo hi > {}", link.display()));
        confiner.attach(&mut cmd).unwrap();
        let status = cmd.status().unwrap();
        assert!(!status.success(), "un symlink no debe permitir escapar");
        assert!(!target.exists());
    }

    #[test]
    #[ignore = "requiere Landlock (Linux 5.13+); ejecutar con --ignored"]
    fn confine_does_not_affect_the_parent() {
        let inside = tempfile::TempDir::new().unwrap();
        let outside = outside_dir();
        let confiner = WriteConfiner::new(&[inside.path().to_path_buf()])
            .unwrap()
            .expect("Landlock debe estar disponible al ejecutar este test explícitamente");
        let mut cmd = Command::new("true");
        confiner.attach(&mut cmd).unwrap();
        assert!(cmd.status().unwrap().success());
        // El proceso de test (padre) sigue pudiendo escribir fuera.
        let parent_file = outside.path().join("parent.txt");
        std::fs::write(&parent_file, "x").unwrap();
        assert!(parent_file.exists());
    }

    #[test]
    fn extra_paths_come_from_env_only() {
        // Sin la variable no se inventan rutas.
        std::env::remove_var("LAI_LANDLOCK_EXTRA_WRITE");
        assert!(extra_write_paths().is_empty());
    }
}
