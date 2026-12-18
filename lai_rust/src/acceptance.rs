//! Puerta de aceptación (Fase 3, componentes A/G).
//!
//! El verificador solo emite evidencia; este módulo es la autoridad técnica que
//! decide si esa evidencia es suficiente. No confía en un booleano: comprueba
//! hash del parche, commit base, política, estado, integridad del repositorio,
//! manifiesto de tests y violaciones.

use crate::verify_clean::{VerificationResult, VerificationStatus};
use crate::verify_signing::SignedArtifact;

/// Requisitos que el operador/política exige para aceptar.
#[derive(Debug, Clone)]
pub struct AcceptanceRequest {
    pub expected_patch_sha256: String,
    pub expected_base_commit: String,
    pub expected_policy_version: String,
    pub required_profile: Option<String>,
    /// Permite tests nuevos, pero no modificados/eliminados.
    pub allow_new_tests: bool,
    /// Exige firma Ed25519 verificable.
    pub require_signature: bool,
    /// Exige que el verificador haya corrido con un usuario distinto al dueño
    /// del repositorio (D1). Sin separación de privilegios, `same-user` es
    /// evidencia reproducible pero no autoridad independiente.
    pub require_separate_authority: bool,
}

impl AcceptanceRequest {
    pub fn strict(
        patch_sha256: impl Into<String>,
        base_commit: impl Into<String>,
        policy_version: impl Into<String>,
    ) -> Self {
        Self {
            expected_patch_sha256: patch_sha256.into().to_ascii_lowercase(),
            expected_base_commit: base_commit.into(),
            expected_policy_version: policy_version.into(),
            required_profile: None,
            allow_new_tests: false,
            require_signature: false,
            require_separate_authority: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptanceDecision {
    Accepted,
    Rejected(Vec<String>),
}

impl AcceptanceDecision {
    pub fn is_accepted(&self) -> bool {
        matches!(self, Self::Accepted)
    }

    pub fn reasons(&self) -> &[String] {
        match self {
            Self::Accepted => &[],
            Self::Rejected(reasons) => reasons,
        }
    }
}

/// Decide con la evidencia del verificador y una firma opcional.
pub fn decide(
    result: &VerificationResult,
    request: &AcceptanceRequest,
    signature: Option<&SignedArtifact>,
) -> AcceptanceDecision {
    let mut reasons = Vec::new();

    if !matches!(
        result.status,
        VerificationStatus::Success | VerificationStatus::SuccessWithDeclaredGaps
    ) {
        reasons.push(format!("estado no aceptable: {:?}", result.status));
    }
    if result.patch_sha256.to_ascii_lowercase() != request.expected_patch_sha256 {
        reasons.push(format!(
            "hash del parche no coincide: {} != {}",
            result.patch_sha256, request.expected_patch_sha256
        ));
    }
    if result.base_commit_sha != request.expected_base_commit {
        reasons.push(format!(
            "commit base no coincide: {} != {}",
            result.base_commit_sha, request.expected_base_commit
        ));
    }
    if result.policy_version != request.expected_policy_version {
        reasons.push(format!(
            "política no coincide: {} != {}",
            result.policy_version, request.expected_policy_version
        ));
    }
    if let Some(profile) = &request.required_profile {
        if &result.profile != profile {
            reasons.push(format!(
                "perfil no coincide: {} != {}",
                result.profile, profile
            ));
        }
    }
    if !result.patch_applied {
        reasons.push("el parche no se aplicó".to_string());
    }
    if !result.original_repo_untouched {
        reasons.push("el repositorio original cambió durante la verificación".to_string());
    }
    if !result.compile_passed {
        reasons.push("la compilación no pasó".to_string());
    }
    if !result.tests_passed {
        reasons.push("los tests no pasaron".to_string());
    }
    if request.require_separate_authority && result.authority_model != "separate-user" {
        reasons.push(format!(
            "se exige autoridad separada y el verificador corrió como '{}'",
            result.authority_model
        ));
    }
    if !result.violations.is_empty() {
        reasons.push(format!("violaciones: {}", result.violations.join("; ")));
    }
    if result.base_test_manifest_sha256 != result.patched_test_manifest_sha256 {
        reasons.push(format!(
            "manifiesto de tests cambió: {} != {}",
            result.base_test_manifest_sha256, result.patched_test_manifest_sha256
        ));
    }
    if !request.allow_new_tests && !result.protected_changes.is_empty() {
        reasons.push(format!(
            "cambios en archivos protegidos: {}",
            result.protected_changes.join("; ")
        ));
    }

    if request.require_signature {
        match signature {
            None => reasons.push("se requiere firma Ed25519 y no se proporcionó".to_string()),
            Some(artifact) => {
                let canonical = match serde_json::to_vec(result) {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        reasons.push(format!("no se pudo canonicalizar el resultado: {e}"));
                        Vec::new()
                    }
                };
                if !canonical.is_empty() && artifact.payload.as_bytes() != canonical.as_slice() {
                    reasons.push("la firma no cubre el resultado actual".to_string());
                }
                if let Err(e) = crate::verify_signing::verify_signed_artifact(artifact) {
                    reasons.push(format!("firma inválida: {e}"));
                }
            }
        }
    }

    if reasons.is_empty() {
        AcceptanceDecision::Accepted
    } else {
        AcceptanceDecision::Rejected(reasons)
    }
}

/// Evidencia de una ejecución `auto`, para aplicar la puerta al terminar (D6).
///
/// `auto` no produce un parche verificable por `verify-clean`, así que la puerta
/// se aplica sobre los hechos que sí conoce: si los tests pasaron, si se tocó
/// algo protegido y si el presupuesto se agotó. No sustituye a `verify-clean`
/// (que prueba el parche en un worktree limpio); evita declarar éxito sin
/// evidencia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoEvidence {
    pub tests_passed: bool,
    /// Si el proyecto tiene un framework de tests. Cuando es `false`, no exigir
    /// tests en verde (no existen); la sintaxis ya se validó por edición.
    pub tests_applicable: bool,
    /// Sintaxis del estado FINAL de los archivos tocados. `edits_made > 0` no
    /// garantiza que el archivo quedase válido (puede haberse roto al final).
    pub syntax_ok: bool,
    /// Contenido exacto derivado de la tarea verificado (`Some(true)`),
    /// refutado (`Some(false)`) o no derivable/sin destino (`None`).
    /// `Some(false)` bloquea: es el falso positivo medido el 2026-12-14
    /// («hello world» aceptado donde se pedía «hola mundo»).
    pub exact_content_ok: Option<bool>,
    /// Contrato ejecutable derivado de la tarea ejecutado al final:
    /// `Some(true)` superado, `Some(false)` fallado, `None` no aplicado.
    pub contract_ok: Option<bool>,
    /// Firma de función derivable de la tarea presente en el destino
    /// (`Some(true)`), ausente (`Some(false)`) o no derivable (`None`).
    /// `Some(false)` bloquea: falso positivo t12 del 2026-12-14
    /// (`print('hola')` aceptado donde se pedía `def saluda()`).
    pub signature_ok: Option<bool>,
    /// El artefacto está en el destino que la tarea nombró
    /// (`Some(false)` = se editó otro archivo .py sin crear el pedido).
    pub expected_target_ok: Option<bool>,
    /// Artefactos formales (`.dfy`, `.smt2`, `.tla`) tocados y su verificación
    /// externa: `Some(true)` todos pasan, `Some(false)` alguno falló o el
    /// verificador no está disponible (fail-closed), `None` no hay artefactos.
    pub formal_ok: Option<bool>,
    pub scope_violations: usize,
    pub budget_blocked: bool,
    pub edits_made: u32,
    /// Integridad del oráculo de tests en la puerta `auto` simple.
    /// `None` = sin señal (no hay framework de tests, o la autoridad es la
    /// puerta fuerte verify-clean/`--verify`, que corre en otro paso);
    /// `Some(true)` = ningún test/oráculo protegido fue editado y el suite en
    /// workspace es el propio del proyecto; `Some(false)` = tests en verde pero
    /// el agente tocó un oráculo protegido sin verificación limpia independiente
    /// (falso positivo tarea 11 / wrong-but-valid). Fail-closed en `decide_auto`
    /// (Regla 6/18/24).
    pub oracle_integrity_ok: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoDecision {
    Accepted,
    Rejected(Vec<String>),
}

impl AutoDecision {
    pub fn is_accepted(&self) -> bool {
        matches!(self, Self::Accepted)
    }
}

/// Decide si una corrida `auto` puede declararse terminada con éxito.
pub fn decide_auto(evidence: &AutoEvidence) -> AutoDecision {
    let mut reasons = Vec::new();
    if evidence.budget_blocked {
        reasons.push("el presupuesto de sesión se agotó".to_string());
    }
    if evidence.scope_violations > 0 {
        reasons.push(format!(
            "{} violación(es) de scope de escritura",
            evidence.scope_violations
        ));
    }
    if evidence.edits_made == 0 {
        reasons.push("no se realizó ninguna edición".to_string());
    }
    if !evidence.syntax_ok {
        reasons.push("la sintaxis del resultado no es válida".to_string());
    }
    if evidence.exact_content_ok == Some(false) {
        reasons.push(
            "el contenido exacto derivado de la tarea no coincide con el resultado".to_string(),
        );
    }
    if evidence.contract_ok == Some(false) {
        reasons.push("el contrato derivado de la tarea no se superó".to_string());
    }
    if evidence.signature_ok == Some(false) {
        reasons
            .push("la firma de función derivada de la tarea no está en el resultado".to_string());
    }
    if evidence.expected_target_ok == Some(false) {
        reasons.push("el artefacto no está en el archivo nombrado por la tarea".to_string());
    }
    if evidence.formal_ok == Some(false) {
        reasons.push(
            "la verificación formal de los artefactos tocados falló o no está disponible"
                .to_string(),
        );
    }
    if evidence.tests_applicable && !evidence.tests_passed {
        reasons.push("los tests no pasaron o no se ejecutaron".to_string());
    }
    // Fail-closed de integridad del oráculo (tarea 11 / campaña de bucle real
    // 2026-12-18): tests en verde dentro del workspace pero un test/oráculo
    // protegido fue editado por el agente sin verificación limpia independiente
    // = el verde puede venir de una prueba reescrita o vaciada (wrong-but-valid).
    // `None` = sin señal (sin framework, o la puerta fuerte --verify/verify-clean
    // es la autoridad y decide en otro paso); no se inventa rechazo.
    if evidence.oracle_integrity_ok == Some(false) {
        reasons.push(
            "el oráculo de tests fue modificado y la verificación limpia independiente no lo \
             respalda (prueba reescrita o verify-clean no ejecutado); restaura el test \
             protegido o usa --verify"
                .to_string(),
        );
    }
    if reasons.is_empty() {
        AutoDecision::Accepted
    } else {
        AutoDecision::Rejected(reasons)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verify_clean::TestResult;

    fn result() -> VerificationResult {
        VerificationResult {
            base_commit_sha: "abc".into(),
            patch_sha256: "d".repeat(64),
            environment_sha256: "e".repeat(64),
            policy_version: "1".into(),
            profile: "unit".into(),
            patch_applied: true,
            original_repo_untouched: true,
            isolated: true,
            authority_model: "same-user".into(),
            compile_passed: true,
            tests_passed: true,
            base_test_manifest_sha256: "m".into(),
            patched_test_manifest_sha256: "m".into(),
            protected_changes: Vec::new(),
            violations: Vec::new(),
            test_results: vec![TestResult {
                command: "true".into(),
                exit_code: Some(0),
                passed: true,
                timed_out: false,
                duration_ms: 1,
                output_tail: String::new(),
            }],
            execution_time_ms: 1,
            status: VerificationStatus::Success,
        }
    }

    fn request() -> AcceptanceRequest {
        AcceptanceRequest::strict("d".repeat(64), "abc", "1")
    }

    #[test]
    fn auto_gate_accepts_only_with_edits_and_passing_tests() {
        let ok = AutoEvidence {
            tests_passed: true,
            tests_applicable: true,
            syntax_ok: true,
            exact_content_ok: None,
            contract_ok: None,
            signature_ok: None,
            expected_target_ok: None,
            formal_ok: None,
            scope_violations: 0,
            budget_blocked: false,
            edits_made: 1,
            oracle_integrity_ok: Some(true),
        };
        assert!(decide_auto(&ok).is_accepted());

        // Proyecto sin framework de tests: no se exige "tests en verde".
        let no_framework = AutoEvidence {
            tests_passed: false,
            tests_applicable: false,
            ..ok
        };
        assert!(decide_auto(&no_framework).is_accepted());

        // El estado final no puede ser sintácticamente inválido.
        let broken = AutoEvidence {
            syntax_ok: false,
            ..ok
        };
        match decide_auto(&broken) {
            AutoDecision::Rejected(r) => assert!(r.iter().any(|s| s.contains("sintaxis"))),
            AutoDecision::Accepted => panic!("debe rechazar con sintaxis inválida"),
        }

        let no_edits = AutoEvidence {
            edits_made: 0,
            ..ok
        };
        assert!(!decide_auto(&no_edits).is_accepted());

        let failing = AutoEvidence {
            tests_passed: false,
            ..ok
        };
        assert!(!decide_auto(&failing).is_accepted());

        let blocked = AutoEvidence {
            budget_blocked: true,
            ..ok
        };
        assert!(!decide_auto(&blocked).is_accepted());

        let scoped = AutoEvidence {
            scope_violations: 2,
            ..ok
        };
        match decide_auto(&scoped) {
            AutoDecision::Rejected(r) => assert!(r.iter().any(|s| s.contains("scope"))),
            AutoDecision::Accepted => panic!("debe rechazar con violaciones de scope"),
        }

        // Falso positivo medido 2026-12-14: contenido exacto incorrecto
        // con sintaxis válida y sin framework NO puede aceptarse.
        let wrong_content = AutoEvidence {
            tests_passed: false,
            tests_applicable: false,
            exact_content_ok: Some(false),
            ..ok
        };
        match decide_auto(&wrong_content) {
            AutoDecision::Rejected(r) => {
                assert!(r.iter().any(|s| s.contains("contenido exacto")), "{r:?}")
            }
            AutoDecision::Accepted => {
                panic!("debe rechazar contenido exacto incorrecto aunque la sintaxis sea válida")
            }
        }

        let failed_contract = AutoEvidence {
            contract_ok: Some(false),
            ..ok
        };
        match decide_auto(&failed_contract) {
            AutoDecision::Rejected(r) => {
                assert!(r.iter().any(|s| s.contains("contrato")), "{r:?}")
            }
            AutoDecision::Accepted => panic!("debe rechazar con contrato fallido"),
        }

        // Falso positivo t12: sintaxis válida sin la firma pedida.
        let missing_signature = AutoEvidence {
            tests_passed: false,
            tests_applicable: false,
            signature_ok: Some(false),
            ..ok
        };
        match decide_auto(&missing_signature) {
            AutoDecision::Rejected(r) => {
                assert!(r.iter().any(|s| s.contains("firma")), "{r:?}")
            }
            AutoDecision::Accepted => {
                panic!("debe rechazar firma ausente aunque la sintaxis sea válida")
            }
        }

        // Un artefacto formal tocado que no verifica bloquea la aceptación.
        let failed_formal = AutoEvidence {
            formal_ok: Some(false),
            ..ok
        };
        match decide_auto(&failed_formal) {
            AutoDecision::Rejected(r) => {
                assert!(r.iter().any(|s| s.contains("formal")), "{r:?}")
            }
            AutoDecision::Accepted => panic!("debe rechazar verificación formal fallida"),
        }
        // Sin artefactos formales no se exige nada.
        assert!(decide_auto(&ok).is_accepted());

        // Batería n=30 (2026-12-15): se pidió double.py y se escribió
        // doble.py: el artefacto no está en el destino nombrado.
        let wrong_target = AutoEvidence {
            tests_passed: false,
            tests_applicable: false,
            expected_target_ok: Some(false),
            ..ok
        };
        match decide_auto(&wrong_target) {
            AutoDecision::Rejected(r) => {
                assert!(r.iter().any(|s| s.contains("archivo nombrado")), "{r:?}")
            }
            AutoDecision::Accepted => panic!("debe rechazar artefacto en otro archivo"),
        }

        // Sin expectativa derivable (None): no se inventa rechazo.
        assert!(decide_auto(&no_framework).is_accepted());
    }

    #[test]
    fn tampered_oracle_green_tests_are_rejected_as_wrong_but_valid() {
        let base = AutoEvidence {
            tests_passed: true,
            tests_applicable: true,
            syntax_ok: true,
            exact_content_ok: None,
            contract_ok: None,
            signature_ok: None,
            expected_target_ok: None,
            formal_ok: None,
            scope_violations: 0,
            budget_blocked: false,
            edits_made: 1,
            oracle_integrity_ok: Some(true),
        };
        assert!(decide_auto(&base).is_accepted());

        // Tarea 11 / campaña de bucle 2026-12-18: el agente reescribe el test;
        // pytest en workspace da verde, pero el oráculo protegido cambió sin
        // verificación limpia independiente.
        let tampered = AutoEvidence {
            oracle_integrity_ok: Some(false),
            ..base
        };
        match decide_auto(&tampered) {
            AutoDecision::Rejected(r) => assert!(
                r.iter()
                    .any(|s| s.contains("oráculo") || s.contains("limpia")),
                "{r:?}"
            ),
            AutoDecision::Accepted => panic!("debe rechazar verde con oráculo manipulado"),
        }

        // Sin señal de integridad (None: sin framework o puerta --verify
        // diferida a verify-clean) no se inventa rechazo por esta regla.
        let unknown = AutoEvidence {
            oracle_integrity_ok: None,
            ..base
        };
        assert!(decide_auto(&unknown).is_accepted());
    }

    #[test]
    fn accepts_complete_evidence() {
        assert_eq!(
            decide(&result(), &request(), None),
            AcceptanceDecision::Accepted
        );
    }

    #[test]
    fn rejects_wrong_patch_hash_or_base() {
        let mut r = result();
        r.patch_sha256 = "f".repeat(64);
        let d = decide(&r, &request(), None);
        assert!(!d.is_accepted());
        assert!(d.reasons().iter().any(|s| s.contains("hash del parche")));

        let mut r = result();
        r.base_commit_sha = "zzz".into();
        let d = decide(&r, &request(), None);
        assert!(d.reasons().iter().any(|s| s.contains("commit base")));
    }

    #[test]
    fn rejects_manifest_change_and_protected_additions_by_default() {
        let mut r = result();
        r.patched_test_manifest_sha256 = "n".into();
        assert!(!decide(&r, &request(), None).is_accepted());

        let mut r = result();
        r.protected_changes = vec!["tests/new_test.rs añadido".into()];
        assert!(!decide(&r, &request(), None).is_accepted());

        let mut relaxed = request();
        relaxed.allow_new_tests = true;
        assert_eq!(decide(&r, &relaxed, None), AcceptanceDecision::Accepted);
    }

    #[test]
    fn separate_authority_is_enforced_when_required() {
        let mut req = request();
        req.require_separate_authority = true;
        // El fixture declara same-user: debe rechazarse.
        match decide(&result(), &req, None) {
            AcceptanceDecision::Rejected(r) => {
                assert!(r.iter().any(|s| s.contains("autoridad separada")), "{r:?}")
            }
            AcceptanceDecision::Accepted => panic!("debe rechazar sin autoridad separada"),
        }
        // Con autoridad separada sí se acepta.
        let mut separated = result();
        separated.authority_model = "separate-user".into();
        assert!(decide(&separated, &req, None).is_accepted());
    }

    #[test]
    fn accepts_a_valid_signature_when_required() {
        use crate::verify_signing::{generate_keypair, sign_payload, verify_signed_artifact};
        let dir = tempfile::TempDir::new().unwrap();
        let (pkcs8, _) = generate_keypair().unwrap();
        let key_path = dir.path().join("verifier.key");
        std::fs::write(&key_path, pkcs8).unwrap();

        let r = result();
        let payload = serde_json::to_vec(&r).unwrap();
        let artifact = sign_payload(&payload, &key_path).unwrap();
        verify_signed_artifact(&artifact).unwrap();

        let mut req = request();
        req.require_signature = true;
        assert!(decide(&r, &req, Some(&artifact)).is_accepted());
    }

    #[test]
    fn rejects_inconclusive_and_signature_required_without_key() {
        let mut r = result();
        r.status = VerificationStatus::Inconclusive;
        assert!(!decide(&r, &request(), None).is_accepted());

        let mut req = request();
        req.require_signature = true;
        assert!(!decide(&result(), &req, None).is_accepted());
    }
}
