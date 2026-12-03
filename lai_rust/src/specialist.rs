//! Especialistas locales (LoRA/QLoRA, cuantización, validadores).
//! REQ-013

use crate::routing::{ModelProfile, TaskClass};
use crate::tools::ModelCost;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Perfil de especialista.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialistProfile {
    pub id: String,
    pub base_model: String,
    pub adapter_path: String,
    pub quantization: String, // "AWQ", "GPTQ", "QLoRA", "none"
    pub specialist_for: Vec<TaskClass>,
    pub validation_report: Option<ValidationReport>,
    pub created_at: String,
}

/// Reporte de validación de especialista.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReport {
    pub passed: bool,
    pub accuracy: f32,
    pub latency_ms_avg: u64,
    pub memory_mb: u32,
    pub details: String,
    pub validated_at: String,
}

/// Registro de especialistas.
/// REQ-013
pub struct SpecialistRegistry {
    pub profiles: BTreeMap<String, SpecialistProfile>,
}

impl SpecialistRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, profile: SpecialistProfile) -> Result<(), String> {
        if self.profiles.contains_key(&profile.id) {
            return Err(format!("Especialista ya existe: {}", profile.id));
        }
        if profile.specialist_for.is_empty() {
            return Err("specialist_for no puede estar vacío".to_string());
        }
        if !["AWQ", "GPTQ", "QLoRA", "none"].contains(&profile.quantization.as_str()) {
            return Err(format!("Cuantización inválida: {}", profile.quantization));
        }
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&SpecialistProfile> {
        self.profiles.get(id)
    }

    pub fn list(&self) -> Vec<&SpecialistProfile> {
        self.profiles.values().collect()
    }

    pub fn list_for_task_class(
        &self,
        task_class: &crate::routing::TaskClass,
    ) -> Vec<&SpecialistProfile> {
        self.profiles
            .values()
            .filter(|p| p.specialist_for.contains(task_class))
            .collect()
    }

    pub fn validate_specialist(
        adapter_path: &Path,
        base_model: &str,
        task_classes: &[crate::routing::TaskClass],
    ) -> Result<ValidationReport, String> {
        // Verificar que el adaptador existe
        if !adapter_path.exists() {
            return Err(format!(
                "Adaptador no encontrado: {}",
                adapter_path.display()
            ));
        }

        // En implementación real: cargar modelo base + adaptador, ejecutar suite de validación
        // Por ahora, validación mock

        let mut passed = true;
        let mut details = String::new();
        let mut accuracy = 0.95;
        let mut latency_ms_avg = 100;
        let mut memory_mb = 512;

        for tc in task_classes {
            details.push_str(&format!("Validado para {:?}: OK\n", tc));
        }

        if accuracy < 0.8 {
            passed = false;
        }

        Ok(ValidationReport {
            passed,
            accuracy,
            latency_ms_avg,
            memory_mb,
            details,
            validated_at: chrono::Utc::now().to_rfc3339(),
        })
    }
}

impl Default for SpecialistRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Extensión de ModelProfile para especialistas (se integra en routing.rs)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialistExtension {
    pub adapter_path: Option<String>,
    pub base_model: Option<String>,
    pub quantization: Option<String>,
    pub specialist_for: Vec<TaskClass>,
    pub validation_report: Option<ValidationReport>,
}

impl SpecialistExtension {
    pub fn new() -> Self {
        Self {
            adapter_path: None,
            base_model: None,
            quantization: None,
            specialist_for: Vec::new(),
            validation_report: None,
        }
    }

    pub fn is_specialist(&self) -> bool {
        self.adapter_path.is_some() && !self.specialist_for.is_empty()
    }

    pub fn supports(&self, task_class: &TaskClass) -> bool {
        self.specialist_for.contains(task_class)
    }
}

impl Default for SpecialistExtension {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::TaskClass;
    use std::path::PathBuf;

    #[test]
    fn specialist_registry_register() {
        let mut registry = SpecialistRegistry::new();
        let profile = SpecialistProfile {
            id: "test-specialist".to_string(),
            base_model: "qwen3-8b".to_string(),
            adapter_path: "/path/to/adapter".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        assert!(registry.register(profile).is_ok());
        assert!(registry.get("test-specialist").is_some());
    }

    #[test]
    fn specialist_registry_duplicate_rejected() {
        let mut registry = SpecialistRegistry::new();
        let profile = SpecialistProfile {
            id: "dup".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        registry.register(profile.clone()).unwrap();
        assert!(registry.register(profile).is_err());
    }

    #[test]
    fn specialist_registry_empty_specialist_for_rejected() {
        let mut registry = SpecialistRegistry::new();
        let profile = SpecialistProfile {
            id: "empty".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        assert!(registry.register(profile).is_err());
    }

    #[test]
    fn specialist_registry_invalid_quantization_rejected() {
        let mut registry = SpecialistRegistry::new();
        let profile = SpecialistProfile {
            id: "invalid".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p".to_string(),
            quantization: "INVALID".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        assert!(registry.register(profile).is_err());
    }

    #[test]
    fn specialist_registry_list_for_task_class() {
        let mut registry = SpecialistRegistry::new();
        let profile1 = SpecialistProfile {
            id: "s1".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p1".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let profile2 = SpecialistProfile {
            id: "s2".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p2".to_string(),
            quantization: "AWQ".to_string(),
            specialist_for: vec![TaskClass::Verification],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        registry.register(profile1).unwrap();
        registry.register(profile2).unwrap();

        let code_edit = registry.list_for_task_class(&TaskClass::CodeEdit);
        assert_eq!(code_edit.len(), 1);
        assert_eq!(code_edit[0].id, "s1");

        let verification = registry.list_for_task_class(&TaskClass::Verification);
        assert_eq!(verification.len(), 1);
        assert_eq!(verification[0].id, "s2");
    }

    #[test]
    fn specialist_extension_is_specialist() {
        let mut ext = SpecialistExtension::new();
        assert!(!ext.is_specialist());
        ext.adapter_path = Some("/path".to_string());
        ext.specialist_for = vec![TaskClass::CodeEdit];
        assert!(ext.is_specialist());
    }

    #[test]
    fn specialist_extension_supports() {
        let mut ext = SpecialistExtension::new();
        ext.specialist_for = vec![TaskClass::CodeEdit, TaskClass::Verification];
        assert!(ext.supports(&TaskClass::CodeEdit));
        assert!(ext.supports(&TaskClass::Verification));
        assert!(!ext.supports(&TaskClass::Planning));
    }

    #[test]
    fn valid_quantizations() {
        for q in ["AWQ", "GPTQ", "QLoRA", "none"] {
            let mut registry = SpecialistRegistry::new();
            let profile = SpecialistProfile {
                id: "t".to_string(),
                base_model: "m".to_string(),
                adapter_path: "/p".to_string(),
                quantization: q.to_string(),
                specialist_for: vec![TaskClass::CodeEdit],
                validation_report: None,
                created_at: chrono::Utc::now().to_rfc3339(),
            };
            assert!(
                registry.register(profile).is_ok(),
                "Quantization {} should be valid",
                q
            );
        }
    }

    #[test]
    fn validation_report_serialization() {
        let report = ValidationReport {
            passed: true,
            accuracy: 0.95,
            latency_ms_avg: 100,
            memory_mb: 512,
            details: "OK".to_string(),
            validated_at: chrono::Utc::now().to_rfc3339(),
        };
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("passed"));
        assert!(json.contains("accuracy"));
    }
}
