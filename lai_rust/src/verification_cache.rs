//! Caché local y conservadora de resultados de verificación externa.
//!
//! La caché solo reutiliza veredictos **concluyentes** (`Safe`/`Unsafe`) y la
//! clave SHA-256 liga la versión del esquema, la ruta de solvers, el verificador
//! y su identidad (binario/versión/artefactos), los argumentos, el contenido
//! normalizado de la fuente y las dependencias. `Unknown`/`Timeout` nunca se
//! guardan ni se reutilizan.
//!
//! Decisión de diseño (Reglas 0/16/17/22): SQLite local, sin red; si la caché
//! falla o está corrupta, el llamador sigue verificando (degradación segura).
//! No se eliminan comentarios del hash estructural porque podrían contener
//! directivas con semántica (p. ej. atributos o anotaciones).
//!
//! Origen de la idea (reimplementación limpia en Rust; el código de DeepPilot
//! es propietario y no se copia): `verification/cache.py` (DeepPilot).

use crate::contracts::ExternalVerdict;
use crate::external_verifiers::ExternalVerificationResult;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Versión del esquema y de las reglas de clave de la caché.
pub const VERIFICATION_CACHE_VERSION: u32 = 1;

/// Variable de entorno para desactivar la caché o fijar un archivo SQLite.
pub const VERIFICATION_CACHE_ENV: &str = "LAI_VERIFICATION_CACHE";

/// Configuración interpretada de `LAI_VERIFICATION_CACHE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerificationCacheSetting {
    Disabled,
    Default,
    Custom(PathBuf),
}

/// Interpreta el valor de `LAI_VERIFICATION_CACHE`.
///
/// `0/off/false/no/none/disabled` deshabilita; vacío/`1/on/true/yes` usa la ruta
/// por defecto; cualquier otra cosa se interpreta como ruta explícita.
pub fn parse_cache_setting(value: Option<&str>) -> VerificationCacheSetting {
    let Some(raw) = value else {
        return VerificationCacheSetting::Default;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return VerificationCacheSetting::Default;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" | "none" | "disabled" => VerificationCacheSetting::Disabled,
        "1" | "on" | "true" | "yes" => VerificationCacheSetting::Default,
        _ => VerificationCacheSetting::Custom(PathBuf::from(trimmed)),
    }
}

/// Ruta por defecto de la caché local (`~/.lai/verification_cache.sqlite`).
pub fn default_verification_cache_path() -> PathBuf {
    let home = dirs::home_dir()
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".lai").join("verification_cache.sqlite")
}

/// Abre la caché por defecto según el entorno. Devuelve `None` si está
/// desactivada o si no se puede abrir (nunca impide verificar).
pub fn open_default_verification_cache() -> Option<VerificationCache> {
    let value = std::env::var(VERIFICATION_CACHE_ENV).ok();
    let path = match parse_cache_setting(value.as_deref()) {
        VerificationCacheSetting::Disabled => return None,
        VerificationCacheSetting::Default => default_verification_cache_path(),
        VerificationCacheSetting::Custom(path) => path,
    };
    match VerificationCache::open(&path) {
        Ok(cache) => Some(cache),
        Err(err) => {
            eprintln!(
                "[verification-cache] aviso: caché local deshabilitada ({}): {err}",
                path.display()
            );
            None
        }
    }
}

/// ¿El veredicto externo es concluyente y por tanto cacheable?
pub fn is_conclusive_verdict(verdict: &ExternalVerdict) -> bool {
    matches!(verdict, ExternalVerdict::Safe | ExternalVerdict::Unsafe)
}

/// Normaliza la fuente para la clave: quita BOM UTF-8 inicial y unifica saltos
/// de línea (`CRLF`/`CR` → `LF`). No elimina comentarios ni espacios.
pub fn normalize_source_for_cache(source: &str) -> String {
    let without_bom = source.strip_prefix('\u{feff}').unwrap_or(source);
    without_bom.replace("\r\n", "\n").replace('\r', "\n")
}

/// SHA-256 hexadecimal en minúsculas.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Componentes de la clave de caché de una verificación externa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationCacheKeyParts {
    /// Cadena ordenada de verificadores candidatos (p. ej. `["z3", "cvc5"]`).
    pub route: Vec<String>,
    /// Verificador efectivo que produce el resultado.
    pub verifier: String,
    /// Identidad del ejecutable/versión/artefactos relevantes.
    pub verifier_identity: String,
    /// Argumentos/herramientas que afectan al resultado (sin la ruta del archivo).
    pub arguments: Vec<String>,
    /// Contenido de la fuente a verificar.
    pub source: String,
    /// Dependencias `(etiqueta, huella)` ordenables; p. ej. `include`, `.cfg`.
    pub dependencies: Vec<(String, String)>,
}

fn hash_field(hasher: &mut Sha256, label: &str, value: &str) {
    hasher.update(b"field");
    hasher.update((label.len() as u64).to_le_bytes());
    hasher.update(label.as_bytes());
    hasher.update((value.len() as u64).to_le_bytes());
    hasher.update(value.as_bytes());
}

fn build_key_with_version(parts: &VerificationCacheKeyParts, version: u32) -> String {
    let mut hasher = Sha256::new();
    hash_field(&mut hasher, "domain", "lai-verification-cache");
    hash_field(&mut hasher, "version", &version.to_string());
    // El orden de la ruta importa: refleja la política de fallback.
    for (idx, candidate) in parts.route.iter().enumerate() {
        hash_field(&mut hasher, &format!("route[{idx}]"), candidate);
    }
    hash_field(&mut hasher, "verifier", &parts.verifier);
    hash_field(&mut hasher, "identity", &parts.verifier_identity);
    for (idx, arg) in parts.arguments.iter().enumerate() {
        hash_field(&mut hasher, &format!("arg[{idx}]"), arg);
    }
    let normalized = normalize_source_for_cache(&parts.source);
    hash_field(&mut hasher, "source", &normalized);
    let mut deps: Vec<&(String, String)> = parts.dependencies.iter().collect();
    deps.sort();
    deps.dedup();
    for (label, fingerprint) in deps {
        hash_field(&mut hasher, "dep", label);
        hash_field(&mut hasher, "dep-fingerprint", fingerprint);
    }
    format!("{:x}", hasher.finalize())
}

/// Construye la clave SHA-256 de la caché con la versión vigente.
pub fn build_verification_cache_key(parts: &VerificationCacheKeyParts) -> String {
    build_key_with_version(parts, VERIFICATION_CACHE_VERSION)
}

/// Caché SQLite local de resultados de verificación externa.
pub struct VerificationCache {
    conn: Connection,
}

impl VerificationCache {
    /// Abre (o crea) la caché en `path`.
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    format!(
                        "no se pudo crear el directorio de caché {}: {e}",
                        parent.display()
                    )
                })?;
            }
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))?;
        Self::from_connection(conn)
    }

    /// Abre una caché en memoria (pruebas).
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        Self::from_connection(conn)
    }

    fn from_connection(conn: Connection) -> Result<Self, String> {
        conn.busy_timeout(Duration::from_secs(2))
            .map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS verification_cache (
                cache_key TEXT PRIMARY KEY,
                schema_version INTEGER NOT NULL,
                verifier TEXT NOT NULL,
                verdict TEXT NOT NULL,
                result_json TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_verification_cache_created
                ON verification_cache(created_at);",
        )
        .map_err(|e| format!("no se pudo inicializar el esquema: {e}"))?;
        Ok(Self { conn })
    }

    /// Busca una entrada concluyente. Devuelve `None` si falta, está corrupta,
    /// es de otro esquema o no es concluyente.
    pub fn lookup(&self, key: &str) -> Option<ExternalVerificationResult> {
        if key.is_empty() {
            return None;
        }
        let found: Option<(String, String, String)> = self
            .conn
            .query_row(
                "SELECT verifier, verdict, result_json
                 FROM verification_cache
                 WHERE cache_key = ?1 AND schema_version = ?2",
                params![key, VERIFICATION_CACHE_VERSION as i64],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .ok()
            .flatten();
        let (stored_verifier, stored_verdict, result_json) = found?;
        let mut result: ExternalVerificationResult = serde_json::from_str(&result_json).ok()?;
        if result.verifier != stored_verifier || !is_conclusive_verdict(&result.verdict) {
            return None;
        }
        let expected_verdict = serde_json::to_string(&result.verdict).ok()?;
        if expected_verdict != stored_verdict {
            return None;
        }
        // Un acierto no ejecutó al verificador: se declara honestamente.
        result.cached = true;
        result.duration_ms = 0;
        Some(result)
    }

    /// Guarda un resultado solo si es concluyente. Devuelve `false` sin escribir
    /// para `Unknown`/`Timeout` o claves vacías.
    pub fn store(&self, key: &str, result: &ExternalVerificationResult) -> Result<bool, String> {
        if key.is_empty() || !is_conclusive_verdict(&result.verdict) {
            return Ok(false);
        }
        let mut to_store = result.clone();
        to_store.cached = false;
        let verdict_json = serde_json::to_string(&to_store.verdict).map_err(|e| e.to_string())?;
        let result_json = serde_json::to_string(&to_store).map_err(|e| e.to_string())?;
        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO verification_cache
                    (cache_key, schema_version, verifier, verdict, result_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    key,
                    VERIFICATION_CACHE_VERSION as i64,
                    &to_store.verifier,
                    verdict_json,
                    result_json,
                    created_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(true)
    }

    /// Número de entradas almacenadas (diagnóstico y pruebas).
    pub fn entry_count(&self) -> Result<usize, String> {
        self.conn
            .query_row("SELECT COUNT(*) FROM verification_cache", [], |row| {
                row.get::<_, i64>(0)
            })
            .map(|n| n.max(0) as usize)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::external_verifiers::ExternalVerificationResult;

    fn sample_result(verdict: ExternalVerdict, verifier: &str) -> ExternalVerificationResult {
        ExternalVerificationResult {
            verifier: verifier.to_string(),
            verdict,
            details: "detalle".to_string(),
            duration_ms: 1234,
            exit_code: Some(0),
            stdout: "out".to_string(),
            stderr: String::new(),
            counterexample: None,
            cached: false,
        }
    }

    fn key_parts(source: &str) -> VerificationCacheKeyParts {
        VerificationCacheKeyParts {
            route: vec!["z3".to_string(), "cvc5".to_string()],
            verifier: "z3".to_string(),
            verifier_identity: "exe=/bin/z3;version=4.13".to_string(),
            arguments: vec!["-smt2".to_string()],
            source: source.to_string(),
            dependencies: vec![("include:a.dfy".to_string(), "hash-a".to_string())],
        }
    }

    #[test]
    fn key_is_stable_for_equivalent_input() {
        let a = build_verification_cache_key(&key_parts("(check-sat)\r\n"));
        let b = build_verification_cache_key(&key_parts("\u{feff}(check-sat)\n"));
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn key_changes_on_source_comments_and_whitespace() {
        let base = build_verification_cache_key(&key_parts("(check-sat)\n"));
        let comment = build_verification_cache_key(&key_parts("; comment\n(check-sat)\n"));
        let space = build_verification_cache_key(&key_parts("(check-sat)\n "));
        assert_ne!(base, comment, "no se eliminan comentarios del hash");
        assert_ne!(base, space);
    }

    #[test]
    fn key_changes_on_identity_arguments_route_and_dependencies() {
        let base_parts = key_parts("(check-sat)\n");
        let base = build_verification_cache_key(&base_parts);

        let mut other = base_parts.clone();
        other.verifier_identity = "exe=/bin/z3;version=4.14".to_string();
        assert_ne!(base, build_verification_cache_key(&other));

        let mut other = base_parts.clone();
        other.arguments = vec!["-smt2".to_string(), "--stats".to_string()];
        assert_ne!(base, build_verification_cache_key(&other));

        let mut other = base_parts.clone();
        other.route = vec!["cvc5".to_string(), "z3".to_string()];
        assert_ne!(base, build_verification_cache_key(&other));

        let mut other = base_parts.clone();
        other.verifier = "cvc5".to_string();
        assert_ne!(base, build_verification_cache_key(&other));

        let mut other = base_parts.clone();
        other.dependencies = vec![("include:a.dfy".to_string(), "hash-b".to_string())];
        assert_ne!(base, build_verification_cache_key(&other));

        let mut other = base_parts.clone();
        other
            .dependencies
            .push(("include:b.dfy".to_string(), "hash-b".to_string()));
        assert_ne!(base, build_verification_cache_key(&other));
    }

    #[test]
    fn key_ignores_dependency_order() {
        let mut a = key_parts("(check-sat)\n");
        a.dependencies = vec![
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "2".to_string()),
        ];
        let mut b = a.clone();
        b.dependencies.reverse();
        assert_eq!(
            build_verification_cache_key(&a),
            build_verification_cache_key(&b)
        );
    }

    #[test]
    fn key_changes_with_cache_schema_version() {
        let parts = key_parts("(check-sat)\n");
        let v1 = build_key_with_version(&parts, 1);
        let v2 = build_key_with_version(&parts, 2);
        assert_ne!(v1, v2);
    }

    #[test]
    fn cache_roundtrips_safe_and_unsafe_but_never_unknown_or_timeout() {
        let cache = VerificationCache::open_in_memory().unwrap();
        let key = "k1";

        let safe = sample_result(ExternalVerdict::Safe, "z3");
        assert!(cache.store(key, &safe).unwrap());
        let hit = cache.lookup(key).expect("debe encontrar Safe");
        assert!(matches!(hit.verdict, ExternalVerdict::Safe));
        assert!(hit.cached);
        assert_eq!(hit.duration_ms, 0);
        assert_eq!(hit.verifier, "z3");
        assert_eq!(hit.details, "detalle");

        let unsafe_result = sample_result(ExternalVerdict::Unsafe, "cvc5");
        assert!(cache.store("k2", &unsafe_result).unwrap());
        let hit = cache.lookup("k2").expect("debe encontrar Unsafe");
        assert!(matches!(hit.verdict, ExternalVerdict::Unsafe));

        for (idx, verdict) in [ExternalVerdict::Unknown, ExternalVerdict::Timeout]
            .into_iter()
            .enumerate()
        {
            let key = format!("non-conclusive-{idx}");
            assert!(!cache.store(&key, &sample_result(verdict, "z3")).unwrap());
            assert!(cache.lookup(&key).is_none());
        }
        assert_eq!(cache.entry_count().unwrap(), 2);
    }

    #[test]
    fn cache_rejects_corrupt_or_non_conclusive_rows() {
        let cache = VerificationCache::open_in_memory().unwrap();
        cache
            .conn
            .execute(
                "INSERT INTO verification_cache
                    (cache_key, schema_version, verifier, verdict, result_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0)",
                params![
                    "corrupt",
                    VERIFICATION_CACHE_VERSION as i64,
                    "z3",
                    "\"Safe\"",
                    "{no-json"
                ],
            )
            .unwrap();
        assert!(cache.lookup("corrupt").is_none());

        let unknown = sample_result(ExternalVerdict::Unknown, "z3");
        let verdict_json = serde_json::to_string(&unknown.verdict).unwrap();
        cache
            .conn
            .execute(
                "INSERT INTO verification_cache
                    (cache_key, schema_version, verifier, verdict, result_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0)",
                params![
                    "stale-unknown",
                    VERIFICATION_CACHE_VERSION as i64,
                    "z3",
                    verdict_json,
                    serde_json::to_string(&unknown).unwrap()
                ],
            )
            .unwrap();
        assert!(cache.lookup("stale-unknown").is_none());

        let valid = sample_result(ExternalVerdict::Safe, "z3");
        cache
            .conn
            .execute(
                "INSERT INTO verification_cache
                    (cache_key, schema_version, verifier, verdict, result_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0)",
                params![
                    "wrong-verifier",
                    VERIFICATION_CACHE_VERSION as i64,
                    "cvc5",
                    "\"Safe\"",
                    serde_json::to_string(&valid).unwrap()
                ],
            )
            .unwrap();
        assert!(cache.lookup("wrong-verifier").is_none());

        cache
            .conn
            .execute(
                "INSERT INTO verification_cache
                    (cache_key, schema_version, verifier, verdict, result_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0)",
                params![
                    "old-schema",
                    999_i64,
                    "z3",
                    "\"Safe\"",
                    serde_json::to_string(&valid).unwrap()
                ],
            )
            .unwrap();
        assert!(cache.lookup("old-schema").is_none());
    }

    #[test]
    fn cache_persists_across_reopen() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("nested").join("verification.sqlite");
        let key = build_verification_cache_key(&key_parts("(check-sat)\n"));
        {
            let cache = VerificationCache::open(&path).unwrap();
            cache
                .store(&key, &sample_result(ExternalVerdict::Safe, "z3"))
                .unwrap();
        }
        let reopened = VerificationCache::open(&path).unwrap();
        let hit = reopened.lookup(&key).expect("persistió tras reabrir");
        assert!(matches!(hit.verdict, ExternalVerdict::Safe));
        assert!(hit.cached);
    }

    #[test]
    fn open_on_invalid_path_returns_error_instead_of_panicking() {
        let tmp = tempfile::tempdir().unwrap();
        // Un directorio existente no puede abrirse como archivo SQLite.
        let err = VerificationCache::open(tmp.path()).err();
        assert!(err.is_some());
    }

    #[test]
    fn parses_env_setting() {
        assert_eq!(parse_cache_setting(None), VerificationCacheSetting::Default);
        assert_eq!(
            parse_cache_setting(Some("  ")),
            VerificationCacheSetting::Default
        );
        for off in ["0", "off", "OFF", "false", "no", "none", "disabled"] {
            assert_eq!(
                parse_cache_setting(Some(off)),
                VerificationCacheSetting::Disabled,
                "{off}"
            );
        }
        for default in ["1", "on", "true", "YES"] {
            assert_eq!(
                parse_cache_setting(Some(default)),
                VerificationCacheSetting::Default,
                "{default}"
            );
        }
        assert_eq!(
            parse_cache_setting(Some(" C:\\cache\\v.sqlite ")),
            VerificationCacheSetting::Custom(PathBuf::from("C:\\cache\\v.sqlite"))
        );
    }
}
