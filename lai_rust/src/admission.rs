//! Admisión de hardware (P0 #1 del plan v2.0).
//!
//! Antes de ejecutar un agente se comprueba que el equipo puede sostenerlo.
//! Todo lo que se publica es **medido** en este sistema; lo que no se puede
//! leer queda como `None` y la admisión pasa a `Unknown`, que **nunca** se
//! trata como `Accept` (fail-closed).
//!
//! No se estiman pesos ni KV cache sin metadatos del modelo: el operador
//! declara la necesidad con `need_mb` (pesos + KV + runtime) y aquí solo se
//! compara con la memoria disponible real. Inventar esa cifra sería un dato
//! falso con forma de precisión (Reglas 6, 7 y 11).

use serde::Serialize;

/// Perfil operativo según la RAM física del equipo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// ≤ 6 GB: micro-modelos ≤ 1.5B, contexto corto, sin concurrencia.
    UltraLow,
    /// 8–12 GB: modelos 1.5B–3B, contexto medio, carga secuencial.
    Low,
    /// ≥ 16 GB: modelos 3B–8B, contexto amplio.
    Medium,
    /// No se pudo medir la RAM: no se asume ningún tier.
    Unknown,
}

impl Tier {
    pub fn from_ram_mb(total_ram_mb: Option<u64>) -> Self {
        match total_ram_mb {
            None => Tier::Unknown,
            Some(mb) if mb <= 6 * 1024 => Tier::UltraLow,
            Some(mb) if mb < 16 * 1024 => Tier::Low,
            Some(_) => Tier::Medium,
        }
    }

    /// Límites recomendados para este tier. Son cotas conservadoras, no una
    /// promesa de rendimiento.
    pub fn recommendation(self) -> (Option<f64>, Option<u32>) {
        // (parámetros máximos en miles de millones, contexto recomendado)
        match self {
            Tier::UltraLow => (Some(1.5), Some(1536)),
            Tier::Low => (Some(3.0), Some(3072)),
            Tier::Medium => (Some(8.0), Some(8192)),
            Tier::Unknown => (None, None),
        }
    }
}

/// Veredicto de admisión.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Admission {
    Accept,
    Warn,
    Reject,
    Unknown,
}

impl Admission {
    /// Solo `Accept` permite ejecutar sin reservas adicionales.
    pub fn is_go(self) -> bool {
        matches!(self, Admission::Accept)
    }
}

/// Hechos de hardware medidos en este equipo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hardware {
    pub total_ram_mb: Option<u64>,
    pub available_ram_mb: Option<u64>,
    pub physical_cores: Option<u32>,
    pub logical_cores: Option<u32>,
    pub avx2: bool,
    pub avx512: bool,
    pub disk_free_mb: Option<u64>,
    pub gpu_vram_mb: Option<u64>,
}

impl Hardware {
    /// Sonda real del sistema. En plataformas sin `/proc` devuelve campos
    /// `None`; nunca valores supuestos.
    pub fn probe(disk_path: &std::path::Path) -> Self {
        let meminfo = std::fs::read_to_string("/proc/meminfo").ok();
        let (total, available) = match meminfo.as_deref() {
            Some(text) => parse_meminfo(text),
            None => (None, None),
        };
        let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").ok();
        let (physical, logical, flags) = match cpuinfo.as_deref() {
            Some(text) => parse_cpuinfo(text),
            None => (None, None, CpuFlags::default()),
        };

        // Detect GPU VRAM (reuse logic from init_wizard)
        let gpu_vram_mb = detect_gpu_vram();

        Self {
            total_ram_mb: total,
            available_ram_mb: available,
            physical_cores: physical,
            logical_cores: logical,
            avx2: flags.avx2,
            avx512: flags.avx512,
            disk_free_mb: disk_free_mb(disk_path),
            gpu_vram_mb,
        }
    }
}

/// Detecta VRAM de GPU disponible. Devuelve `None` si no se puede determinar.
fn detect_gpu_vram() -> Option<u64> {
    // Try nvidia-smi first (NVIDIA)
    if let Ok(output) = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                if let Ok(vram) = line.trim().parse::<u64>() {
                    return Some(vram);
                }
            }
        }
    }

    // Try rocm-smi (AMD)
    if let Ok(output) = std::process::Command::new("rocm-smi")
        .args(["--showmeminfo", "vram", "--json"])
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Ok(_json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                // AMD rocm-smi JSON parsing would go here
                // For simplicity, return None for now
            }
        }
    }

    None
}

/// Resultado de la admisión, listo para publicar como JSON estable.
#[derive(Debug, Clone, Serialize)]
pub struct AdmissionReport {
    pub status: Admission,
    pub tier: Tier,
    /// Necesidad declarada por el operador (pesos + KV + runtime), en MB.
    pub requested_mb: Option<u64>,
    /// Reserva aplicada (sistema + margen) en MB.
    pub reserve_mb: Option<u64>,
    /// Modelo máximo recomendado (miles de millones de parámetros).
    pub recommended_max_params_b: Option<f64>,
    /// Contexto recomendado.
    pub recommended_context: Option<u32>,
    /// Motivos legibles, en orden de evaluación.
    pub reasons: Vec<String>,
    pub hardware: Hardware,
}

/// Margen que se reserva para el sistema operativo y picos del runtime.
///
/// 512 MB fijos + 10 % de la RAM total. Es una política declarada, no una
/// medición; por eso aparece en el informe.
pub fn reserve_mb(total_ram_mb: u64) -> u64 {
    512 + total_ram_mb / 10
}

/// Decide si el equipo admite la ejecución.
///
/// - Sin memoria medible → `Unknown` (jamás `Accept`).
/// - Con `need_mb`: si `need + reserve > disponible` → `Reject`.
/// - Sin `need_mb`: `Reject` si el disponible es menor que 1 GB, `Warn` si
///   queda por debajo de 2 GB o el tier es `Unknown`, `Accept` en otro caso.
pub fn admit(hw: &Hardware, need_mb: Option<u64>) -> AdmissionReport {
    let tier = Tier::from_ram_mb(hw.total_ram_mb);
    let (max_params, ctx) = tier.recommendation();
    let mut reasons = Vec::new();

    let available = match (hw.available_ram_mb, hw.total_ram_mb) {
        (Some(a), Some(_)) => a,
        _ => {
            reasons.push("no se pudo leer la memoria disponible (/proc/meminfo)".to_string());
            return AdmissionReport {
                status: Admission::Unknown,
                tier,
                requested_mb: need_mb,
                reserve_mb: None,
                recommended_max_params_b: max_params,
                recommended_context: ctx,
                reasons,
                hardware: hw.clone(),
            };
        }
    };
    let total = hw.total_ram_mb.unwrap_or(available);
    let reserve = reserve_mb(total);

    let mut status = Admission::Accept;
    if let Some(need) = need_mb {
        let required = need.saturating_add(reserve);
        if required > available {
            status = Admission::Reject;
            reasons.push(format!(
                "necesita {need} MB + {reserve} MB de reserva = {required} MB, \
                 pero solo hay {available} MB disponibles"
            ));
        } else {
            reasons.push(format!(
                "{need} MB + {reserve} MB de reserva caben en {available} MB disponibles"
            ));
        }
    }

    if status != Admission::Reject {
        if available < 1024 {
            status = Admission::Reject;
            reasons.push(format!(
                "memoria disponible crítica: {available} MB < 1024 MB"
            ));
        } else if available < 2048 {
            status = Admission::Warn;
            reasons.push(format!("memoria disponible baja: {available} MB < 2048 MB"));
        }
        if matches!(tier, Tier::Unknown) && status == Admission::Accept {
            status = Admission::Warn;
            reasons.push("tier desconocido: se aplica el límite más conservador".to_string());
        }
        if let Some(logical) = hw.logical_cores {
            if let Some(physical) = hw.physical_cores {
                if logical > physical {
                    reasons.push(format!(
                        "SMT detectado ({physical} físicos, {logical} lógicos): \
                         no saturar todos los hilos en CPU-only"
                    ));
                }
            }
        }
    }

    AdmissionReport {
        status,
        tier,
        requested_mb: need_mb,
        reserve_mb: Some(reserve),
        recommended_max_params_b: max_params,
        recommended_context: ctx,
        reasons,
        hardware: hw.clone(),
    }
}

/// `MemTotal` y `MemAvailable` de `/proc/meminfo`, en MB.
fn parse_meminfo(text: &str) -> (Option<u64>, Option<u64>) {
    let mut total = None;
    let mut available = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("MemTotal:") => total = parts.next().and_then(|v| v.parse::<u64>().ok()),
            Some("MemAvailable:") => available = parts.next().and_then(|v| v.parse::<u64>().ok()),
            _ => {}
        }
    }
    (total.map(|kb| kb / 1024), available.map(|kb| kb / 1024))
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct CpuFlags {
    avx2: bool,
    avx512: bool,
}

/// Núcleos físicos (pares `physical id`/`core id` únicos), lógicos y flags.
fn parse_cpuinfo(text: &str) -> (Option<u32>, Option<u32>, CpuFlags) {
    use std::collections::HashSet;

    let mut logical = 0u32;
    let mut cores: HashSet<(String, String)> = HashSet::new();
    let mut flags = CpuFlags::default();
    let mut physical_id: Option<String> = None;
    let mut core_id: Option<String> = None;

    for line in text.lines() {
        let mut parts = line.splitn(2, ':');
        let key = parts.next().unwrap_or("").trim();
        let value = parts.next().unwrap_or("").trim();
        match key {
            "processor" => {
                logical += 1;
                if let (Some(p), Some(c)) = (physical_id.take(), core_id.take()) {
                    cores.insert((p, c));
                }
            }
            "physical id" => physical_id = Some(value.to_string()),
            "core id" => core_id = Some(value.to_string()),
            "flags" | "Features" => {
                for flag in value.split_whitespace() {
                    match flag {
                        "avx2" => flags.avx2 = true,
                        "avx512f" => flags.avx512 = true,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if let (Some(p), Some(c)) = (physical_id.take(), core_id.take()) {
        cores.insert((p, c));
    }

    let physical = if cores.is_empty() {
        None
    } else {
        Some(cores.len() as u32)
    };
    let logical = if logical == 0 { None } else { Some(logical) };
    (physical, logical, flags)
}

/// Espacio libre del sistema de archivos que contiene `path`, en MB.
#[cfg(unix)]
fn disk_free_mb(path: &std::path::Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `statvfs` inicializa la estructura; el puntero proviene de un
    // CString válido durante la llamada.
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stat) != 0 {
            return None;
        }
        let block = stat.f_frsize.max(1);
        Some(stat.f_bavail.saturating_mul(block) / (1024 * 1024))
    }
}

#[cfg(not(unix))]
fn disk_free_mb(_path: &std::path::Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(total: Option<u64>, available: Option<u64>) -> Hardware {
        Hardware {
            total_ram_mb: total,
            available_ram_mb: available,
            physical_cores: Some(4),
            logical_cores: Some(8),
            avx2: true,
            avx512: false,
            disk_free_mb: Some(10_000),
            gpu_vram_mb: None,
        }
    }

    #[test]
    fn tier_boundaries_are_explicit() {
        assert_eq!(Tier::from_ram_mb(Some(4 * 1024)), Tier::UltraLow);
        assert_eq!(Tier::from_ram_mb(Some(6 * 1024)), Tier::UltraLow);
        assert_eq!(Tier::from_ram_mb(Some(8 * 1024)), Tier::Low);
        assert_eq!(Tier::from_ram_mb(Some(15 * 1024)), Tier::Low);
        assert_eq!(Tier::from_ram_mb(Some(16 * 1024)), Tier::Medium);
        assert_eq!(Tier::from_ram_mb(None), Tier::Unknown);
    }

    #[test]
    fn unknown_memory_is_never_accept() {
        let report = admit(&hw(None, None), None);
        assert_eq!(report.status, Admission::Unknown);
        assert!(!report.status.is_go());
        assert_eq!(report.tier, Tier::Unknown);
    }

    #[test]
    fn rejects_when_the_request_does_not_fit() {
        // 16 GB totales: reserva 512 + 1638 = 2150 MB. Con 4000 disponibles,
        // pedir 3000 no cabe (5150 > 4000).
        let report = admit(&hw(Some(16 * 1024), Some(4000)), Some(3000));
        assert_eq!(report.status, Admission::Reject);
        assert!(report
            .reasons
            .iter()
            .any(|r| r.contains("no caben") || r.contains("pero solo hay")));
    }

    #[test]
    fn accepts_when_the_request_fits() {
        let report = admit(&hw(Some(16 * 1024), Some(12_000)), Some(4000));
        assert_eq!(report.status, Admission::Accept);
        assert!(report.status.is_go());
    }

    #[test]
    fn low_memory_warns_then_rejects() {
        let warn = admit(&hw(Some(16 * 1024), Some(1500)), None);
        assert_eq!(warn.status, Admission::Warn);

        let reject = admit(&hw(Some(16 * 1024), Some(800)), None);
        assert_eq!(reject.status, Admission::Reject);
    }

    #[test]
    fn parses_meminfo_kb_to_mb() {
        let text = "MemTotal:       16384000 kB\nMemFree:   100 kB\nMemAvailable:    8192000 kB\n";
        assert_eq!(parse_meminfo(text), (Some(16_000), Some(8_000)));
        assert_eq!(parse_meminfo("sin datos"), (None, None));
    }

    #[test]
    fn parses_physical_and_logical_cores_and_flags() {
        let text = "\
processor\t: 0
physical id\t: 0
core id\t\t: 0
flags\t\t: fpu avx2 avx512f

processor\t: 1
physical id\t: 0
core id\t\t: 1
flags\t\t: fpu avx2
";
        let (physical, logical, flags) = parse_cpuinfo(text);
        assert_eq!(physical, Some(2));
        assert_eq!(logical, Some(2));
        assert!(flags.avx2);
        assert!(flags.avx512);
    }

    #[test]
    fn smt_is_reported_not_hidden() {
        let report = admit(&hw(Some(16 * 1024), Some(8000)), None);
        assert!(report.reasons.iter().any(|r| r.contains("SMT detectado")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn real_probe_reads_memory_and_cores() {
        let hw = Hardware::probe(std::path::Path::new("."));
        let total = hw.total_ram_mb.expect("/proc/meminfo en Linux");
        assert!(total > 0, "RAM total medida debe ser > 0");
        assert!(hw.available_ram_mb.is_some());
        assert!(hw.logical_cores.unwrap_or(0) > 0);
        // La admisión con datos reales no puede quedar en Unknown.
        assert_ne!(admit(&hw, None).status, Admission::Unknown);
    }
}
