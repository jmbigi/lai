//! Cuantización AWQ/GPTQ post-entrenamiento.
//! REQ-016

#[cfg(feature = "ml")]
use anyhow::{Context, Result};
#[cfg(feature = "ml")]
use serde::{Deserialize, Serialize};
#[cfg(feature = "ml")]
use std::path::{Path, PathBuf};
#[cfg(feature = "ml")]
use std::process::Command;

/// Método de cuantización.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum QuantMethod {
    AWQ,
    GPTQ,
}

/// Configuración de cuantización.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantizationConfig {
    pub method: QuantMethod,
    pub bits: u8,
    pub group_size: usize,
    pub model_path: PathBuf,
    pub output_path: PathBuf,
    pub calib_path: Option<PathBuf>,
    pub calib_samples: usize,
    pub version: String, // llama.cpp version
}

impl Default for QuantizationConfig {
    fn default() -> Self {
        Self {
            method: QuantMethod::AWQ,
            bits: 4,
            group_size: 128,
            model_path: PathBuf::from(""),
            output_path: PathBuf::from("model.gguf"),
            calib_path: None,
            calib_samples: 512,
            version: "latest".to_string(),
        }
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
    pub bits: u8,
    pub group_size: usize,
    pub duration_secs: u64,
}

/// Cuantizador AWQ/GPTQ.
/// REQ-016
pub struct Quantizer {
    pub config: QuantizationConfig,
}

impl Quantizer {
    pub fn new(config: QuantizationConfig) -> Self {
        Self { config }
    }

    /// Ejecuta cuantización.
    pub fn quantize(&self) -> Result<QuantizationResult, String> {
        let start_time = std::time::Instant::now();

        // Verificar modelo de entrada
        if !self.config.model_path.exists() {
            return Err(format!(
                "Modelo no encontrado: {}",
                self.config.model_path.display()
            ));
        }

        let original_size = std::fs::metadata(&self.config.model_path)
            .map(|m| m.len() / 1024 / 1024)
            .unwrap_or(0);

        // Ejecutar cuantización via llama.cpp
        let result = match self.config.method {
            QuantMethod::AWQ => self.run_awq()?,
            QuantMethod::GPTQ => self.run_gptq()?,
        };

        let quantized_size = std::fs::metadata(&self.config.output_path)
            .map(|m| m.len() / 1024 / 1024)
            .unwrap_or(0);

        let compression_ratio = if quantized_size > 0 {
            original_size as f32 / quantized_size as f32
        } else {
            0.0
        };

        let duration_secs = start_time.elapsed().as_secs();

        Ok(QuantizationResult {
            quantized_model_path: self.config.output_path.clone(),
            original_size_mb: original_size,
            quantized_size_mb: quantized_size,
            compression_ratio,
            perplexity_delta: None, // Calcular si hay dataset de eval
            method: self.config.method,
            bits: self.config.bits,
            group_size: self.config.group_size,
            duration_secs,
        })
    }

    fn run_awq(&self) -> Result<(), String> {
        // Ejecutar llama.cpp quantize con método AWQ
        // llama.cpp quantize --awq --group-size <N> --bits <B> <input> <output>
        let mut cmd = Command::new("llama-quantize");
        cmd.arg("--awq")
            .arg("--group-size")
            .arg(self.config.group_size.to_string())
            .arg("--bits")
            .arg(self.config.bits.to_string())
            .arg(&self.config.model_path)
            .arg(&self.config.output_path);

        if let Some(calib) = &self.config.calib_path {
            cmd.arg("--calib-data").arg(calib);
        }

        let output = cmd
            .output()
            .map_err(|e| format!("Error ejecutando llama-quantize: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("AWQ cuantización falló: {}", stderr));
        }

        Ok(())
    }

    fn run_gptq(&self) -> Result<(), String> {
        // Ejecutar llama.cpp quantize con método GPTQ
        let mut cmd = Command::new("llama-quantize");
        cmd.arg("--gptq")
            .arg("--group-size")
            .arg(self.config.group_size.to_string())
            .arg("--bits")
            .arg(self.config.bits.to_string())
            .arg(&self.config.model_path)
            .arg(&self.config.output_path);

        if let Some(calib) = &self.config.calib_path {
            cmd.arg("--calib-data").arg(calib);
        }

        let output = cmd
            .output()
            .map_err(|e| format!("Error ejecutando llama-quantize: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("GPTQ cuantización falló: {}", stderr));
        }

        Ok(())
    }

    /// Genera datos de calibración desde dataset.
    pub fn generate_calibration_data(
        model_path: &Path,
        data_path: &Path,
        output_path: &Path,
        n_samples: usize,
    ) -> Result<(), String> {
        // Generar datos de calibración para AWQ/GPTQ
        // llama.cpp puede generar datos de calibración automáticamente
        let mut cmd = Command::new("llama-quantize");
        cmd.arg("--calib-gen")
            .arg("--calib-samples")
            .arg(n_samples.to_string())
            .arg(model_path)
            .arg(output_path);

        let output = cmd
            .output()
            .map_err(|e| format!("Error generando calibración: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Generación calibración falló: {}", stderr));
        }

        Ok(())
    }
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
        assert_eq!(config.group_size, 128);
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
    fn quantization_result_serialization() {
        let result = QuantizationResult {
            quantized_model_path: PathBuf::from("model.gguf"),
            original_size_mb: 5000,
            quantized_size_mb: 1500,
            compression_ratio: 3.33,
            perplexity_delta: Some(0.05),
            method: QuantMethod::AWQ,
            bits: 4,
            group_size: 128,
            duration_secs: 300,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("quantized_model_path"));
        assert!(json.contains("compression_ratio"));
    }

    #[test]
    fn quantization_method_serialization() {
        let awq = QuantMethod::AWQ;
        let gptq = QuantMethod::GPTQ;
        assert_eq!(serde_json::to_string(&awq).unwrap(), "\"AWQ\"");
        assert_eq!(serde_json::to_string(&gptq).unwrap(), "\"GPTQ\"");
    }
}
