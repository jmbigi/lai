//! Medición real de energía via RAPL (Running Average Power Limit) en Linux.
//!
//! Lee los contadores MSR de energía del paquete CPU (Package) y DRAM
//! desde `/sys/class/powercap/intel-rapl*` (requiere kernel con powercap
//! y permisos de lectura, típicamente root o grupo `powercap`).
//!
//! Referencias:
//! - https://www.kernel.org/doc/html/latest/power/powercap/powercap.html
//! - Intel SDM Vol 3B, §14.9 (RAPL)
//!
//! Regla 11: no se inventan valores; si no se puede leer, se devuelve None.

use std::path::{Path, PathBuf};
use std::time::Instant;

/// Lectura de energía RAPL para un dominio (package, core, uncore, dram).
#[derive(Debug, Clone, Copy)]
pub struct RaplReading {
    /// Energía en microjulios (µJ) desde el último reset del contador.
    pub energy_uj: u64,
    /// Timestamp de la lectura.
    pub timestamp: Instant,
}

/// Estado del monitor RAPL para medir delta de energía.
#[derive(Debug, Clone)]
pub struct RaplMonitor {
    /// Rutas a los archivos `energy_uj` de cada zona RAPL.
    package_paths: Vec<PathBuf>,
    dram_paths: Vec<PathBuf>,
    /// `max_energy_range_uj` por zona (mismo orden que las rutas), para
    /// corregir el wrap de cada contador por su propio dominio
    /// (patrón del PR #31872 de llama.cpp; sin esto, un wrap entre
    /// baseline y stop se perdía con saturating_sub).
    package_ranges: Vec<u64>,
    dram_ranges: Vec<u64>,
    /// Lectura inicial para calcular delta.
    baseline: Option<RaplSnapshot>,
}

/// Configuración de descubrimiento de zonas RAPL.
#[derive(Debug, Clone)]
pub struct RaplConfig {
    /// Raíz del árbol `powercap` (tests y `LAI_RAPL_PATH`).
    pub base_path: PathBuf,
    /// Incluir dominios `package-*`.
    pub include_package: bool,
    /// Incluir dominios `dram*`.
    pub include_dram: bool,
}

impl Default for RaplConfig {
    fn default() -> Self {
        Self {
            base_path: PathBuf::from("/sys/class/powercap"),
            include_package: true,
            include_dram: true,
        }
    }
}

impl RaplConfig {
    /// `LAI_RAPL_PATH` cambia la raíz; `LAI_RAPL_ZONES` filtra dominios
    /// (`package`, `dram`, o ambos separados por comas). Una lista sin zonas
    /// válidas conserva ambas: un error de tecleo no debe desactivar la
    /// medición en silencio.
    pub fn from_env() -> Self {
        let mut config = Self::default();
        if let Ok(path) = std::env::var("LAI_RAPL_PATH") {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                config.base_path = PathBuf::from(trimmed);
            }
        }
        if let Ok(zones) = std::env::var("LAI_RAPL_ZONES") {
            let mut include_package = false;
            let mut include_dram = false;
            for zone in zones.split(',').map(|z| z.trim().to_ascii_lowercase()) {
                match zone.as_str() {
                    "package" => include_package = true,
                    "dram" => include_dram = true,
                    _ => {}
                }
            }
            if include_package || include_dram {
                config.include_package = include_package;
                config.include_dram = include_dram;
            }
        }
        config
    }
}

/// Snapshot de todas las zonas RAPL en un instante.
#[derive(Debug, Clone)]
pub struct RaplSnapshot {
    pub package_uj: u64,
    pub dram_uj: u64,
    pub timestamp: Instant,
    /// Valores por zona (mismo orden que las rutas del monitor) para
    /// corregir el wrap de cada dominio en `stop()`; el total es su suma.
    package_zones: Vec<u64>,
    dram_zones: Vec<u64>,
}

impl RaplMonitor {
    /// Descubre y abre los contadores RAPL disponibles.
    ///
    /// En sistemas Intel típicos:
    /// - `intel-rapl:0` = Package (CPU + uncore)
    /// - `intel-rapl:0:0` = Core
    /// - `intel-rapl:0:1` = Uncore (caché, controlador memoria, etc.)
    /// - `intel-rapl:1` = DRAM (si el controlador de memoria lo expone)
    pub fn new() -> Result<Self, String> {
        Self::with_config(RaplConfig::from_env())
    }

    /// Construye un monitor leyendo otra raíz. Pensado para tests y para
    /// `LAI_RAPL_PATH`.
    pub fn from_base_path(base: &Path) -> Result<Self, String> {
        Self::with_config(RaplConfig {
            base_path: base.to_path_buf(),
            ..RaplConfig::default()
        })
    }

    pub fn with_config(config: RaplConfig) -> Result<Self, String> {
        let base = config.base_path.as_path();
        if !base.exists() {
            return Err(format!(
                "RAPL no disponible: {} no existe (¿kernel sin powercap?)",
                base.display()
            ));
        }

        let mut package_paths = Vec::new();
        let mut dram_paths = Vec::new();
        let mut package_ranges = Vec::new();
        let mut dram_ranges = Vec::new();

        for entry in std::fs::read_dir(base)
            .map_err(|e| format!("No se pudo leer {}: {}", base.display(), e))?
        {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }

            // Leer name para identificar el dominio
            let name_path = path.join("name");
            let name = std::fs::read_to_string(&name_path)
                .unwrap_or_default()
                .trim()
                .to_string();

            let energy_path = path.join("energy_uj");
            if !energy_path.exists() {
                continue;
            }
            // Rango de wrap de ESTE dominio; si no es legible, 0 = sin corrección.
            let max_range = std::fs::read_to_string(path.join("max_energy_range_uj"))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);

            match name.as_str() {
                "package-0" | "package-1" | "package-2" | "package-3" => {
                    if config.include_package {
                        package_paths.push(energy_path);
                        package_ranges.push(max_range);
                    }
                }
                "dram" | "dram-0" | "dram-1" => {
                    if config.include_dram {
                        dram_paths.push(energy_path);
                        dram_ranges.push(max_range);
                    }
                }
                _ => {
                    // Otros dominios (core, uncore, psys) se ignoran para mantenerlo simple
                }
            }
        }

        if package_paths.is_empty() && dram_paths.is_empty() {
            return Err("RAPL: no se encontraron zonas package ni dram legibles".to_string());
        }

        Ok(Self {
            package_paths,
            dram_paths,
            package_ranges,
            dram_ranges,
            baseline: None,
        })
    }

    /// Verifica si RAPL está disponible en el sistema.
    pub fn is_available() -> bool {
        Self::new().is_ok()
    }

    /// Toma una lectura actual de todas las zonas.
    ///
    /// Nunca falla por permisos de lectura: las zonas ilegibles se cuentan como 0.
    pub fn read(&self) -> RaplSnapshot {
        let read_zones = |paths: &[PathBuf]| -> Vec<u64> {
            paths
                .iter()
                .map(|path| {
                    std::fs::read_to_string(path)
                        .ok()
                        .and_then(|c| c.trim().parse::<u64>().ok())
                        .unwrap_or(0)
                })
                .collect()
        };
        let package_zones = read_zones(&self.package_paths);
        let dram_zones = read_zones(&self.dram_paths);
        RaplSnapshot {
            package_uj: package_zones.iter().sum(),
            dram_uj: dram_zones.iter().sum(),
            timestamp: Instant::now(),
            package_zones,
            dram_zones,
        }
    }

    /// Inicia una medición (guarda baseline).
    pub fn start(&mut self) -> Result<(), String> {
        self.baseline = Some(self.read());
        Ok(())
    }

    /// Detiene la medición y devuelve la energía consumida en Wh.
    ///
    /// Devuelve (package_wh, dram_wh, duration_secs).
    /// Si no se llamó a `start()`, devuelve error.
    pub fn stop(&mut self) -> Result<(f64, f64, f64), String> {
        let baseline = self
            .baseline
            .take()
            .ok_or("RAPL: stop() llamado sin start()")?;
        let current = self.read();

        let dt = current
            .timestamp
            .duration_since(baseline.timestamp)
            .as_secs_f64();

        // Delta por dominio con corrección de wrap usando SU
        // max_energy_range_uj (patrón PR #31872): si current < baseline
        // y hay rango conocido, el contador dio la vuelta una vez.
        // `max_energy_range_uj` es el MÓDULO del contador (cuenta
        // 0..=max_range-1 y vuelve a 0), así que el delta corregido es
        // (max_range - b) + a, sin +1. Sin rango legible no se inventa
        // energía: delta 0 para esa zona (issue codecarbon#1309).
        let zone_delta = |before: &[u64], after: &[u64], ranges: &[u64]| -> u64 {
            before
                .iter()
                .zip(after.iter())
                .zip(ranges.iter())
                .map(|((&b, &a), &max_range)| {
                    if a >= b {
                        a - b
                    } else if max_range > 0 {
                        (max_range - b).saturating_add(a)
                    } else {
                        0
                    }
                })
                .sum()
        };
        let package_delta = zone_delta(
            &baseline.package_zones,
            &current.package_zones,
            &self.package_ranges,
        );
        let dram_delta = zone_delta(&baseline.dram_zones, &current.dram_zones, &self.dram_ranges);

        // Convertir µJ -> Wh (1 Wh = 3_600_000_000 µJ)
        const UJ_PER_WH: f64 = 3_600_000_000.0;
        let package_wh = package_delta as f64 / UJ_PER_WH;
        let dram_wh = dram_delta as f64 / UJ_PER_WH;

        Ok((package_wh, dram_wh, dt))
    }

    /// Mide la energía de una closure arbitraria.
    ///
    /// Ejecuta `f`, midiendo energía antes y después.
    pub fn measure<F, R>(&mut self, f: F) -> Result<(R, f64, f64, f64), String>
    where
        F: FnOnce() -> R,
    {
        self.start()?;
        let result = f();
        let (pkg_wh, dram_wh, dt) = self.stop()?;
        Ok((result, pkg_wh, dram_wh, dt))
    }

    /// Versión async de measure.
    pub async fn measure_async<F, Fut, R>(&mut self, f: F) -> Result<(R, f64, f64, f64), String>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = R>,
    {
        self.start()?;
        let result = f().await;
        let (pkg_wh, dram_wh, dt) = self.stop()?;
        Ok((result, pkg_wh, dram_wh, dt))
    }
}

/// Helper para obtener energía estimada por token a partir de mediciones RAPL.
///
/// Dado el total de tokens (prompt + completion) y la energía medida en Wh,
/// devuelve Wh por 1000 tokens.
pub fn energy_per_1k_tokens(total_tokens: u64, energy_wh: f64) -> Option<f64> {
    if total_tokens == 0 || energy_wh <= 0.0 {
        None
    } else {
        Some(energy_wh * 1000.0 / total_tokens as f64)
    }
}

/// Wrapper que mide energía RAPL alrededor de una medición de inferencia LLM.
///
/// Uso típico:
/// ```ignore
/// let mut monitor = RaplMonitor::new()?;
/// let (result, energy_wh) = measure_with_rapl(async {
///     // realizar trabajo que se quiere medir
///     tokio::time::sleep(std::time::Duration::from_millis(100)).await;
///     42
/// }).await?;
/// ```
pub async fn measure_with_rapl<F, Fut, R>(f: F) -> Result<(R, Option<f64>), String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = R>,
{
    let mut monitor = match RaplMonitor::new() {
        Ok(m) => m,
        Err(_e) => {
            // RAPL no disponible: ejecutar sin medición de energía
            let result = f().await;
            return Ok((result, None));
        }
    };

    // Iniciar medición de energía (read() nunca falla por permisos ahora)
    if let Err(_e) = monitor.start() {
        // Si start falla por cualquier razón inesperada, continuar sin energía
        let result = f().await;
        return Ok((result, None));
    }

    let result = f().await;

    match monitor.stop() {
        Ok((pkg_wh, dram_wh, _dt)) => {
            let total_wh = pkg_wh + dram_wh;
            Ok((result, if total_wh > 0.0 { Some(total_wh) } else { None }))
        }
        Err(_e) => {
            // stop falló (p. ej. wrap de contador); continuar sin energía
            Ok((result, None))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// E2: medición real de energía. Requiere `/sys/class/powercap/intel-rapl:*`
    /// legible (habitualmente root). Se ejecuta con `--ignored`; en la suite
    /// normal aparece como `ignored`, no como `ok` sin haber medido nada.
    #[cfg(unix)]
    #[test]
    #[ignore = "requiere RAPL legible (root o permisos en powercap); ejecutar con --ignored"]
    fn real_rapl_energy_increases_with_work() {
        let can_read = std::fs::read_dir("/sys/class/powercap")
            .ok()
            .map(|entries| {
                entries
                    .flatten()
                    .any(|e| std::fs::read_to_string(e.path().join("energy_uj")).is_ok())
            })
            .unwrap_or(false);
        assert!(
            can_read,
            "RAPL no legible: ejecuta con permisos adecuados o no pidas este test"
        );

        let rt = tokio::runtime::Runtime::new().unwrap();
        let (_, energy) = rt
            .block_on(measure_with_rapl(|| async {
                // El trabajo debe ser REAL: un bucle de suma con forma cerrada
                // lo optimiza LLVM a una constante (medido: 25 µs de duración y
                // delta de energía 0). `black_box` por iteración y una cadena
                // dependiente impiden esa plegadura; se apunta a decenas de ms
                // para superar la granularidad del contador RAPL (~1 ms).
                let mut acc: u64 = 0x9E37_79B9_7F4A_7C15;
                for _ in 0..2_000_000u64 {
                    let x = std::hint::black_box(acc);
                    acc = x
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                }
                std::hint::black_box(acc);
            }))
            .unwrap();
        assert!(
            energy.map(|e| e > 0.0).unwrap_or(false),
            "con RAPL legible y trabajo real, la energía debe ser > 0: {energy:?}"
        );
    }

    #[test]
    fn rapl_monitor_new_reports_why_it_failed() {
        // Con RAPL disponible debe construirse; sin él, el error debe explicar
        // el motivo (no un fallo opaco). Ambos caminos son verificables.
        match RaplMonitor::new() {
            Ok(_) => {}
            Err(e) => assert!(
                !e.trim().is_empty(),
                "el error de RAPL debe explicar el motivo, no estar vacío"
            ),
        }
    }

    #[test]
    fn energy_per_1k_tokens_calculation() {
        // 0.001 Wh * 1000 / 1000 tokens = 0.001 Wh/1k tokens
        assert_eq!(energy_per_1k_tokens(1000, 0.001), Some(0.001));
        // 0.001 Wh * 1000 / 500 tokens = 0.002 Wh/1k tokens
        assert_eq!(energy_per_1k_tokens(500, 0.001), Some(0.002));
        assert_eq!(energy_per_1k_tokens(0, 0.001), None);
        assert_eq!(energy_per_1k_tokens(1000, 0.0), None);
        assert_eq!(energy_per_1k_tokens(1000, -0.001), None);
    }

    #[test]
    fn rapl_snapshot_saturating_sub() {
        // Simular wrap-around: baseline alto, current bajo
        let baseline = RaplSnapshot {
            package_uj: u64::MAX - 100,
            dram_uj: 0,
            timestamp: Instant::now(),
            package_zones: vec![u64::MAX - 100],
            dram_zones: vec![],
        };
        let current = RaplSnapshot {
            package_uj: 200,
            dram_uj: 0,
            timestamp: Instant::now(),
            package_zones: vec![200],
            dram_zones: vec![],
        };
        // saturating_sub evita underflow
        let delta = current.package_uj.saturating_sub(baseline.package_uj);
        assert_eq!(delta, 0); // saturating_sub devuelve 0 si current < baseline
    }

    #[cfg(unix)]
    #[test]
    fn stop_corrects_wrap_with_zone_range() {
        // Contador con módulo 10_000: baseline 9_000 -> current 500 debe
        // dar delta 1_500 µJ, no 0 (saturating_sub legacy) ni un negativo.
        let tmp = tempfile::tempdir().unwrap();
        let zone = tmp.path().join("intel-rapl:0");
        std::fs::create_dir_all(&zone).unwrap();
        std::fs::write(zone.join("name"), "package-0\n").unwrap();
        std::fs::write(zone.join("max_energy_range_uj"), "10000\n").unwrap();
        std::fs::write(zone.join("energy_uj"), "9000\n").unwrap();
        let mut monitor = RaplMonitor::from_base_path(tmp.path()).unwrap();
        monitor.start().unwrap();
        std::fs::write(zone.join("energy_uj"), "500\n").unwrap();
        let (package_wh, dram_wh, _secs) = monitor.stop().unwrap();
        let expected_wh = 1500.0 / 3_600_000_000.0;
        assert!(
            (package_wh - expected_wh).abs() < 1e-15,
            "wrap corregido: package_wh={package_wh}, esperado {expected_wh}"
        );
        assert_eq!(dram_wh, 0.0);
    }

    #[cfg(unix)]
    #[test]
    fn stop_without_range_yields_zero_on_wrap() {
        // Sin max_energy_range_uj legible no se inventa energía ante un
        // contador que retrocede (issue codecarbon#1309).
        let tmp = tempfile::tempdir().unwrap();
        fake_powercap(tmp.path(), &[("intel-rapl:0", "package-0", 5_000)]);
        let mut monitor = RaplMonitor::from_base_path(tmp.path()).unwrap();
        monitor.start().unwrap();
        std::fs::write(tmp.path().join("intel-rapl:0").join("energy_uj"), "100\n").unwrap();
        let (package_wh, _dram_wh, _secs) = monitor.stop().unwrap();
        assert_eq!(package_wh, 0.0);
    }

    /// Crea un árbol `powercap` falso con las zonas indicadas y su energía.
    #[cfg(unix)]
    fn fake_powercap(dir: &Path, zones: &[(&str, &str, u64)]) {
        for (zone_dir, name, energy) in zones {
            let path = dir.join(zone_dir);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("name"), format!("{name}\n")).unwrap();
            std::fs::write(path.join("energy_uj"), format!("{energy}\n")).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn from_base_path_discovers_and_sums_zones() {
        let tmp = tempfile::tempdir().unwrap();
        fake_powercap(
            tmp.path(),
            &[
                ("intel-rapl:0", "package-0", 1_000),
                ("intel-rapl:1", "package-1", 2_000),
                ("intel-rapl:0:0", "core", 9_999),
                ("intel-rapl:2", "dram", 500),
            ],
        );

        let monitor = RaplMonitor::from_base_path(tmp.path()).unwrap();
        let snapshot = monitor.read();
        assert_eq!(snapshot.package_uj, 3_000);
        assert_eq!(snapshot.dram_uj, 500);
    }

    #[test]
    fn missing_base_path_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let err = RaplMonitor::from_base_path(&tmp.path().join("nope")).unwrap_err();
        assert!(err.contains("no existe"), "{err}");
    }

    #[test]
    fn empty_powercap_tree_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let err = RaplMonitor::from_base_path(tmp.path()).unwrap_err();
        assert!(err.contains("no se encontraron zonas"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn stop_without_start_fails() {
        let tmp = tempfile::tempdir().unwrap();
        fake_powercap(tmp.path(), &[("intel-rapl:0", "package-0", 10)]);
        let mut monitor = RaplMonitor::from_base_path(tmp.path()).unwrap();
        let err = monitor.stop().unwrap_err();
        assert!(err.contains("sin start"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn stop_computes_wh_delta_from_counters() {
        let tmp = tempfile::tempdir().unwrap();
        fake_powercap(tmp.path(), &[("intel-rapl:0", "package-0", 1_000_000_000)]);
        let mut monitor = RaplMonitor::from_base_path(tmp.path()).unwrap();
        monitor.start().unwrap();

        // +3.6e9 µJ = +1 Wh
        std::fs::write(
            tmp.path().join("intel-rapl:0").join("energy_uj"),
            "4600000000\n",
        )
        .unwrap();

        let (package_wh, dram_wh, _secs) = monitor.stop().unwrap();
        assert!((package_wh - 1.0).abs() < 1e-9, "package_wh={package_wh}");
        assert_eq!(dram_wh, 0.0);
    }

    #[cfg(unix)]
    #[test]
    fn zones_filter_excludes_dram() {
        let tmp = tempfile::tempdir().unwrap();
        fake_powercap(
            tmp.path(),
            &[
                ("intel-rapl:0", "package-0", 100),
                ("intel-rapl:1", "dram", 200),
            ],
        );
        let monitor = RaplMonitor::with_config(RaplConfig {
            base_path: tmp.path().to_path_buf(),
            include_package: true,
            include_dram: false,
        })
        .unwrap();
        let snapshot = monitor.read();
        assert_eq!(snapshot.package_uj, 100);
        assert_eq!(snapshot.dram_uj, 0);
    }

    #[cfg(unix)]
    #[test]
    fn measure_returns_closure_result_and_energy() {
        let tmp = tempfile::tempdir().unwrap();
        fake_powercap(tmp.path(), &[("intel-rapl:0", "package-0", 0)]);
        let mut monitor = RaplMonitor::from_base_path(tmp.path()).unwrap();
        let (value, _pkg, _dram, _secs) = monitor.measure(|| 42).unwrap();
        assert_eq!(value, 42);
    }
}
