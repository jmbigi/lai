//! Cuantización post-entrenamiento a GGUF con `llama-quantize` (llama.cpp).
//! REQ-016
//!
//! Interfaz real verificada contra `llama-quantize --help` (build 12567):
//!
//! ```text
//! llama-quantize model-f32.gguf [model-quant.gguf] type [nthreads]
//! ```
//!
//! Es decir, el tipo de cuantización es un argumento **posicional** (p. ej.
//! `Q4_K_M`, `Q5_K_M`, `Q8_0`, `F16`); no existen flags `--awq`/`--gptq`.
//! `QuantMethod::AWQ`/`GPTQ` se conservan como etiquetas de compatibilidad de
//! la API, pero el tipo efectivo lo determina `quant_type`.
//!
//! Variables de entorno:
//! - `LAI_QUANTIZE_BIN`: ruta al binario (por defecto `llama-quantize` en PATH).

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Método de cuantización (etiqueta de compatibilidad; el tipo real es GGUF).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum QuantMethod {
    AWQ,
    GPTQ,
}

/// Configuración de cuantización.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantizationConfig {
    pub method: QuantMethod,
    /// Tipo GGUF real para `llama-quantize` (p. ej. `Q4_K_M`, `Q8_0`, `F16`).
    pub quant_type: String,
    pub bits: u8,
    pub group_size: usize,
    pub model_path: PathBuf,
    pub output_path: PathBuf,
    pub calib_path: Option<PathBuf>,
    pub calib_samples: usize,
    pub version: String,
}

impl Default for QuantizationConfig {
    fn default() -> Self {
        Self {
            method: QuantMethod::AWQ,
            quant_type: "Q4_K_M".to_string(),
            bits: 4,
            group_size: 128,
            model_path: PathBuf::from(""),
            output_path: PathBuf::from("model.gguf"),
            calib_path: None,
            calib_samples: 512,
            version: "llama.cpp".to_string(),
        }
    }
}

impl QuantizationConfig {
    /// Deriva un tipo GGUF razonable a partir de `bits` si `quant_type` está vacío.
    pub fn effective_quant_type(&self) -> String {
        let t = self.quant_type.trim();
        if !t.is_empty() {
            return t.to_string();
        }
        match self.bits {
            2 => "Q2_K",
            3 => "Q3_K_M",
            4 => "Q4_K_M",
            5 => "Q5_K_M",
            6 => "Q6_K",
            8 => "Q8_0",
            _ => "Q4_K_M",
        }
        .to_string()
    }
}

/// Resultado de cuantización.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantizationResult {
    pub quantized_model_path: PathBuf,
    pub original_size_mb: u64,
    pub quantized_size_mb: u64,
    pub compression_ratio: f32,
    pub perplexity_delta: Option<f32>,
    pub method: QuantMethod,
    pub quant_type: String,
    pub bits: u8,
    pub group_size: usize,
    pub duration_secs: u64,
}

/// Cuantizador GGUF vía `llama-quantize`.
/// REQ-016
pub struct Quantizer {
    pub config: QuantizationConfig,
}

impl Quantizer {
    pub fn new(config: QuantizationConfig) -> Self {
        Self { config }
    }

    fn bin() -> String {
        std::env::var("LAI_QUANTIZE_BIN").unwrap_or_else(|_| "llama-quantize".to_string())
    }

    /// Ejecuta la cuantización real.
    pub fn quantize(&self) -> Result<QuantizationResult, String> {
        let start_time = std::time::Instant::now();

        if !self.config.model_path.exists() {
            return Err(format!(
                "Modelo no encontrado: {}",
                self.config.model_path.display()
            ));
        }

        // La calibración real es una importance matrix (`--imatrix`), no un
        // dataset por flag. Se avisa para no ignorar el parámetro en silencio.
        if self.config.calib_path.is_some() {
            eprintln!(
                "aviso: calib_path no lo usa llama-quantize; usa `llama-imatrix` y \
                 LAI_QUANTIZE_EXTRA_ARGS=\"--imatrix <ruta>\"."
            );
        }

        let original_size = std::fs::metadata(&self.config.model_path)
            .map(|m| m.len() / 1024 / 1024)
            .unwrap_or(0);

        let quant_type = self.config.effective_quant_type();
        let bin = Self::bin();

        let mut cmd = Command::new(&bin);
        cmd.arg(&self.config.model_path)
            .arg(&self.config.output_path)
            .arg(&quant_type)
            .arg(num_threads().to_string());

        if let Ok(extra) = std::env::var("LAI_QUANTIZE_EXTRA_ARGS") {
            for arg in extra.split_whitespace() {
                cmd.arg(arg);
            }
        }

        let output = cmd.output().map_err(|e| {
            format!(
                "No se pudo ejecutar '{}': {}. Instala llama.cpp y define LAI_QUANTIZE_BIN si no está en PATH.",
                bin, e
            )
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "llama-quantize falló (código {:?}, tipo {}): {}",
                output.status.code(),
                quant_type,
                stderr.trim()
            ));
        }

        if !self.config.output_path.exists() {
            return Err(format!(
                "llama-quantize terminó pero no generó la salida esperada: {}",
                self.config.output_path.display()
            ));
        }

        let quantized_size = std::fs::metadata(&self.config.output_path)
            .map(|m| m.len() / 1024 / 1024)
            .unwrap_or(0);

        let compression_ratio = if quantized_size > 0 {
            original_size as f32 / quantized_size as f32
        } else {
            0.0
        };

        Ok(QuantizationResult {
            quantized_model_path: self.config.output_path.clone(),
            original_size_mb: original_size,
            quantized_size_mb: quantized_size,
            compression_ratio,
            perplexity_delta: None,
            method: self.config.method,
            quant_type,
            bits: self.config.bits,
            group_size: self.config.group_size,
            duration_secs: start_time.elapsed().as_secs(),
        })
    }

    /// Genera datos de calibración con `llama-imatrix` si está disponible.
    ///
    /// `llama-quantize` actual no acepta `--calib-data`; la calibración real se
    /// hace con importance matrix (`--imatrix`). Este helper produce la imatrix
    /// a partir de un corpus de texto.
    pub fn generate_importance_matrix(
        model_path: &Path,
        corpus_path: &Path,
        output_path: &Path,
    ) -> Result<(), String> {
        let bin = std::env::var("LAI_IMATRIX_BIN").unwrap_or_else(|_| "llama-imatrix".to_string());
        let mut cmd = Command::new(&bin);
        cmd.arg("-m")
            .arg(model_path)
            .arg("-f")
            .arg(corpus_path)
            .arg("-o")
            .arg(output_path)
            .arg("-ngl")
            .arg("0");

        let output = cmd.output().map_err(|e| {
            format!(
                "No se pudo ejecutar '{}': {}. Define LAI_IMATRIX_BIN si no está en PATH.",
                bin, e
            )
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("llama-imatrix falló: {}", stderr.trim()));
        }
        Ok(())
    }
}

fn num_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn quantization_config_defaults() {
        let config = QuantizationConfig::default();
        assert_eq!(config.method, QuantMethod::AWQ);
        assert_eq!(config.bits, 4);
        assert_eq!(config.quant_type, "Q4_K_M");
    }

    #[test]
    fn quantization_config_custom() {
        let config = QuantizationConfig {
            method: QuantMethod::GPTQ,
            bits: 8,
            group_size: 64,
            ..Default::default()
        };
        assert_eq!(config.method, QuantMethod::GPTQ);
        assert_eq!(config.bits, 8);
    }

    #[test]
    fn effective_type_prefers_explicit() {
        let config = QuantizationConfig {
            quant_type: "Q5_K_M".to_string(),
            ..Default::default()
        };
        assert_eq!(config.effective_quant_type(), "Q5_K_M");
    }

    #[test]
    fn effective_type_derives_from_bits() {
        let config = QuantizationConfig {
            quant_type: String::new(),
            bits: 8,
            ..Default::default()
        };
        assert_eq!(config.effective_quant_type(), "Q8_0");
    }

    #[test]
    fn quantization_result_serialization() {
        let result = QuantizationResult {
            quantized_model_path: PathBuf::from("model.gguf"),
            original_size_mb: 5000,
            quantized_size_mb: 1500,
            compression_ratio: 3.33,
            perplexity_delta: Some(0.05),
            method: QuantMethod::AWQ,
            quant_type: "Q4_K_M".to_string(),
            bits: 4,
            group_size: 128,
            duration_secs: 300,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("quantized_model_path"));
        assert!(json.contains("Q4_K_M"));
    }

    #[test]
    fn quantization_method_serialization() {
        assert_eq!(serde_json::to_string(&QuantMethod::AWQ).unwrap(), "\"AWQ\"");
        assert_eq!(
            serde_json::to_string(&QuantMethod::GPTQ).unwrap(),
            "\"GPTQ\""
        );
    }

    #[test]
    fn quantize_fails_explicitly_without_model() {
        let q = Quantizer::new(QuantizationConfig {
            model_path: PathBuf::from("/nonexistent/model.gguf"),
            ..Default::default()
        });
        let err = q.quantize().unwrap_err();
        assert!(err.contains("Modelo no encontrado"));
    }
}
