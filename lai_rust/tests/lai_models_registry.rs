//! Regla 37/38: el registro `lai_models.json` de la raíz debe validar
//! contra el contrato real del router (`ModelRegistry::load` / `ModelProfile`).
//!
//! Evita que un perfil malformado (o el perfil Regla 37 integrado) pase
//! inadvertido: el checker Python valida coherencia con la evidencia y este
//! test valida que el consumidor Rust lo acepta.
use lai::routing::ModelRegistry;
use std::path::Path;

#[test]
fn lai_models_json_valida_contra_model_profile() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.parent().expect("lai_rust debe estar bajo la raiz");
    let registry = ModelRegistry::load(&root.join("lai_models.json"))
        .expect("lai_models.json debe validar contra ModelProfile");
    let profiles = registry.profiles();
    assert!(
        profiles.len() >= 5,
        "se esperaban >=5 perfiles en el registro, hay {}",
        profiles.len()
    );
    let p = profiles
        .iter()
        .find(|p| p.id.starts_with("regla37-"))
        .expect("falta el perfil regla37-* (Regla 37) en lai_models.json");
    assert_eq!(p.model, "qwen2.5-coder:1.5b");
    assert!(p.measured, "el perfil regla37 debe estar medido");
    let rate = p
        .measured_success_rate
        .expect("measured_success_rate requerido en el perfil regla37");
    assert!(
        (f64::from(rate) - 0.833_333).abs() < 1e-2,
        "rate {rate} incoherente con H2 (0.833333)"
    );
    assert_eq!(
        p.measured_sample_size,
        Some(30),
        "n debe ser 30 (suite H2 real_dev_v1)"
    );
    assert!(
        p.endpoint.contains("127.0.0.1") || p.endpoint.contains("localhost"),
        "endpoint no loopback (Regla 4): {}",
        p.endpoint
    );
    assert!(!p.task_classes.is_empty(), "task_classes vacias");
}
