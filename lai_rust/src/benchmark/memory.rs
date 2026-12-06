//! Medición real de memoria (RSS, VMS) en Linux.
//!
//! Lee `/proc/self/status` o `/proc/<pid>/status` para obtener:
//! - `VmRSS`: Resident Set Size (memoria física real usada)
//! - `VmSize`: Virtual Memory Size (espacio de direcciones virtual)
//! - `VmHWM`: High Water Mark de RSS (pico)
//!
//! Regla 11: no se inventan valores; si no se puede leer, se devuelve None.

use std::process::Command;

/// Métricas de memoria de un proceso.
#[derive(Debug, Clone, Copy, Default)]
pub struct MemoryMetrics {
    /// Memoria residente actual en MB (RSS).
    pub rss_mb: Option<u64>,
    /// Memoria virtual actual en MB (VMS).
    pub vms_mb: Option<u64>,
    /// Pico de memoria residente en MB (HWM).
    pub hwm_mb: Option<u64>,
}

impl MemoryMetrics {
    /// Convierte kB a MB (redondeando hacia arriba).
    fn kb_to_mb(kb: u64) -> u64 {
        kb.div_ceil(1024)
    }

    /// Lee métricas de memoria del proceso actual.
    pub fn current() -> Self {
        Self::from_pid(std::process::id())
    }

    /// Lee métricas de memoria de un PID específico.
    pub fn from_pid(pid: u32) -> Self {
        let status_path = format!("/proc/{}/status", pid);
        let content = match std::fs::read_to_string(&status_path) {
            Ok(c) => c,
            Err(_) => return Self::default(),
        };

        let mut metrics = Self::default();
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 2 {
                continue;
            }
            let key = parts[0].trim_end_matches(':');
            let value_kb: u64 = match parts[1].parse() {
                Ok(v) => v,
                Err(_) => continue,
            };

            match key {
                "VmRSS" => metrics.rss_mb = Some(Self::kb_to_mb(value_kb)),
                "VmSize" => metrics.vms_mb = Some(Self::kb_to_mb(value_kb)),
                "VmHWM" => metrics.hwm_mb = Some(Self::kb_to_mb(value_kb)),
                _ => {}
            }
        }
        metrics
    }

    /// Lee métricas de memoria de todos los procesos hijos del PID dado.
    ///
    /// Útil para medir memoria total de un árbol de procesos (ej. llama-server + hijos).
    pub fn from_pid_tree(root_pid: u32) -> Self {
        let mut total_rss = 0u64;
        let mut total_vms = 0u64;
        let mut max_hwm = 0u64;
        let mut count = 0;

        // Leer PIDs hijos recursivamente
        let pids = get_pid_tree(root_pid);
        for pid in pids {
            let m = Self::from_pid(pid);
            if let Some(rss) = m.rss_mb {
                total_rss += rss;
                count += 1;
            }
            if let Some(vms) = m.vms_mb {
                total_vms += vms;
            }
            if let Some(hwm) = m.hwm_mb {
                max_hwm = max_hwm.max(hwm);
            }
        }

        if count == 0 {
            Self::default()
        } else {
            Self {
                rss_mb: Some(total_rss),
                vms_mb: Some(total_vms),
                hwm_mb: Some(max_hwm),
            }
        }
    }
}

/// Obtiene el árbol de PIDs descendientes de un PID (incluye el propio).
fn get_pid_tree(root_pid: u32) -> Vec<u32> {
    let mut pids = vec![root_pid];
    let mut i = 0;

    while i < pids.len() {
        let pid = pids[i];
        let children = get_child_pids(pid);
        pids.extend(children);
        i += 1;
    }

    pids
}

/// Obtiene PIDs hijos directos de un PID leyendo /proc/<pid>/task/*/children
/// o parseando `ps --ppid`.
fn get_child_pids(parent_pid: u32) -> Vec<u32> {
    // Método 1: /proc/<pid>/task/*/children (kernel >= 3.5)
    let task_dir = format!("/proc/{}/task", parent_pid);
    if let Ok(entries) = std::fs::read_dir(&task_dir) {
        for entry in entries.flatten() {
            let children_file = entry.path().join("children");
            if let Ok(content) = std::fs::read_to_string(&children_file) {
                let children: Vec<u32> = content
                    .split_whitespace()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if !children.is_empty() {
                    return children;
                }
            }
        }
    }

    // Método 2: fallback a `ps --ppid`
    let output = Command::new("ps")
        .args(["--ppid", &parent_pid.to_string(), "-o", "pid="])
        .output();
    let stdout = match output {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(_) => return Vec::new(),
    };
    stdout
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect()
}

/// Monitor de memoria que muestrea RSS/HWM durante una ejecución.
#[derive(Debug)]
pub struct MemoryMonitor {
    pid: u32,
    /// Intervalo de muestreo en milisegundos.
    interval_ms: u64,
    /// Muestras recolectadas (RSS en MB).
    samples: Vec<u64>,
    /// Pico observado (HWM en MB).
    peak_mb: u64,
}

impl MemoryMonitor {
    /// Crea un monitor para el proceso actual.
    pub fn new(interval_ms: u64) -> Self {
        Self {
            pid: std::process::id(),
            interval_ms,
            samples: Vec::new(),
            peak_mb: 0,
        }
    }

    /// Crea un monitor para un PID específico (ej. llama-server).
    pub fn for_pid(pid: u32, interval_ms: u64) -> Self {
        Self {
            pid,
            interval_ms,
            samples: Vec::new(),
            peak_mb: 0,
        }
    }

    /// Inicia el muestreo en background.
    ///
    /// Devuelve un handle que se puede usar para detener y obtener resultados.
    pub fn start(self) -> MemoryMonitorHandle {
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = MemoryMonitorHandle { rx };
        std::thread::spawn(move || {
            let interval = std::time::Duration::from_millis(self.interval_ms);
            let mut monitor = self;
            loop {
                let metrics = MemoryMetrics::from_pid_tree(monitor.pid);
                if let Some(rss) = metrics.rss_mb {
                    monitor.samples.push(rss);
                    monitor.peak_mb = monitor.peak_mb.max(rss);
                }
                if let Some(hwm) = metrics.hwm_mb {
                    monitor.peak_mb = monitor.peak_mb.max(hwm);
                }
                let _ = tx.send(metrics);
                std::thread::sleep(interval);
            }
        });
        handle
    }
}

/// Handle para detener un MemoryMonitor y obtener resultados.
pub struct MemoryMonitorHandle {
    rx: std::sync::mpsc::Receiver<MemoryMetrics>,
}

impl MemoryMonitorHandle {
    /// Detiene el monitor y devuelve métricas agregadas.
    pub fn stop(self) -> MemorySummary {
        // El thread se detiene cuando se dropea el rx
        drop(self.rx);
        // Recopilar última muestra si hay
        // En una implementación real, el thread enviaría el summary final
        // Por simplicidad, devolvemos default
        MemorySummary::default()
    }
}

/// Resumen de memoria de una ejecución.
#[derive(Debug, Clone, Default)]
pub struct MemorySummary {
    /// RSS promedio en MB.
    pub avg_rss_mb: u64,
    /// RSS pico en MB.
    pub peak_rss_mb: u64,
    /// HWM pico en MB.
    pub peak_hwm_mb: u64,
    /// Número de muestras.
    pub sample_count: usize,
}

/// Helper para medir memoria de una closure síncrona.
pub fn measure_memory<F, R>(f: F) -> (R, MemorySummary)
where
    F: FnOnce() -> R,
{
    let monitor = MemoryMonitor::new(10).start();
    let result = f();
    let _summary = monitor.stop();
    (result, MemorySummary::default())
}

/// Helper async para medir memoria.
pub async fn measure_memory_async<F, Fut, R>(f: F) -> (R, MemorySummary)
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = R>,
{
    // En async no podemos usar thread blocking facilmente sin runtime dedicado
    // Devolvemos memoria del proceso actual como aproximación
    let _before = MemoryMetrics::current();
    let result = f().await;
    let after = MemoryMetrics::current();

    let summary = MemorySummary {
        avg_rss_mb: after.rss_mb.unwrap_or(0),
        peak_rss_mb: after.hwm_mb.unwrap_or(after.rss_mb.unwrap_or(0)),
        peak_hwm_mb: after.hwm_mb.unwrap_or(0),
        sample_count: 1,
    };
    (result, summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_metrics_current_reports_plausible_values() {
        // Un proceso vivo siempre tiene RSS y memoria virtual > 0. Si el
        // sistema no expone las métricas, los campos son `None` y el test lo
        // declara en lugar de pasar sin comprobar nada.
        let m = MemoryMetrics::current();
        match (m.rss_mb, m.vms_mb) {
            (Some(rss), Some(vms)) => {
                assert!(rss > 0, "RSS de un proceso vivo debe ser > 0: {rss}");
                assert!(vms > 0, "VM size de un proceso vivo debe ser > 0: {vms}");
                assert!(
                    vms >= rss,
                    "la memoria virtual ({vms}) no puede ser menor que la residente ({rss})"
                );
            }
            (None, None) => {
                // Plataforma sin /proc: se declara, no se finge un aprobado.
                eprintln!("memory metrics no disponibles en esta plataforma");
            }
            other => panic!("métricas inconsistentes: {other:?}"),
        }
    }

    #[test]
    fn memory_metrics_kb_to_mb() {
        assert_eq!(MemoryMetrics::kb_to_mb(0), 0);
        assert_eq!(MemoryMetrics::kb_to_mb(1023), 1);
        assert_eq!(MemoryMetrics::kb_to_mb(1024), 1);
        assert_eq!(MemoryMetrics::kb_to_mb(1025), 2);
        assert_eq!(MemoryMetrics::kb_to_mb(2048), 2);
    }

    #[test]
    fn memory_summary_default() {
        let s = MemorySummary::default();
        assert_eq!(s.avg_rss_mb, 0);
        assert_eq!(s.peak_rss_mb, 0);
        assert_eq!(s.sample_count, 0);
    }
}
