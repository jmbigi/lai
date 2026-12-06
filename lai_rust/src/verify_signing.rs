//! Firma Ed25519 del artefacto de verificación (Fase 3, componente A.4).
//!
//! Una firma demuestra **integridad y procedencia**, no corrección. Por eso el
//! verificador emite `VerificationResult` y este módulo solo lo firma: la
//! aceptación sigue siendo una decisión del `PolicyEngine`/operador.
//!
//! Custodia de la clave:
//! - La clave privada (PKCS#8) se lee de `LAI_VERIFIER_SIGNING_KEY` (ruta).
//! - Si la variable no existe, `signing` está deshabilitado; **no** se genera
//!   una clave nueva en cada ejecución (eso no daría identidad estable).
//! - El worker no debe poder escribir esa ruta; el llamador es responsable de
//!   los permisos. Este módulo no la crea ni la modifica.
//! - El artefacto incluye la clave pública para verificación offline.

use anyhow::{Context, Result};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Sobre firmado: el artefacto canónico + firma + clave pública.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedArtifact {
    pub algorithm: String,
    pub public_key_hex: String,
    pub signature_hex: String,
    /// JSON canónico exacto que se firmó (para verificación offline).
    pub payload: String,
}

/// Genera un par de claves PKCS#8. Solo para el operador, nunca automático.
pub fn generate_keypair() -> Result<(Vec<u8>, Vec<u8>)> {
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| anyhow::anyhow!("no se pudo generar la clave Ed25519"))?;
    let keypair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
        .map_err(|e| anyhow::anyhow!("clave generada inválida: {e}"))?;
    Ok((
        pkcs8.as_ref().to_vec(),
        keypair.public_key().as_ref().to_vec(),
    ))
}

/// Firma un payload con la clave privada en `key_path`.
///
/// `key_path` debe apuntar a un PKCS#8 v2 (formato de `generate_keypair`).
pub fn sign_payload(payload: &[u8], key_path: &Path) -> Result<SignedArtifact> {
    let pkcs8 = std::fs::read(key_path)
        .with_context(|| format!("leyendo clave de firma '{}'", key_path.display()))?;
    let keypair = Ed25519KeyPair::from_pkcs8(&pkcs8)
        .map_err(|e| anyhow::anyhow!("clave Ed25519 inválida: {e}"))?;
    let signature = keypair.sign(payload);
    Ok(SignedArtifact {
        algorithm: "ed25519".to_string(),
        public_key_hex: hex::encode(keypair.public_key().as_ref()),
        signature_hex: hex::encode(signature.as_ref()),
        payload: String::from_utf8(payload.to_vec())
            .context("el payload firmado no es UTF-8; usa el JSON del verificador")?,
    })
}

/// Verifica offline una firma contra la clave pública incluida.
pub fn verify_signed_artifact(artifact: &SignedArtifact) -> Result<()> {
    if artifact.algorithm != "ed25519" {
        anyhow::bail!("algoritmo no soportado: {}", artifact.algorithm);
    }
    let public_key =
        hex::decode(&artifact.public_key_hex).context("public_key_hex no es hex válido")?;
    let signature =
        hex::decode(&artifact.signature_hex).context("signature_hex no es hex válido")?;
    UnparsedPublicKey::new(&ED25519, &public_key)
        .verify(artifact.payload.as_bytes(), &signature)
        .map_err(|_| anyhow::anyhow!("firma Ed25519 inválida"))
}

/// Comprueba que la clave privada no sea legible por otros usuarios (D2).
///
/// Una firma con una clave que cualquier proceso puede leer no aporta
/// procedencia. Se exige en Unix que el archivo no tenga permisos de grupo/otros
/// (`mode & 0o077 == 0`) y que sea un archivo regular.
pub fn check_key_custody(key_path: &Path) -> Result<()> {
    let meta = std::fs::metadata(key_path)
        .with_context(|| format!("no se pudo leer la clave {}", key_path.display()))?;
    if !meta.is_file() {
        anyhow::bail!(
            "la clave de firma no es un archivo regular: {}",
            key_path.display()
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mode = meta.mode() & 0o777;
        if mode & 0o077 != 0 {
            anyhow::bail!(
                "la clave {} es accesible por grupo/otros (modo {:o}); \
                 usa `chmod 600` antes de firmar",
                key_path.display(),
                mode
            );
        }
    }
    Ok(())
}

/// Firma el JSON de un `VerificationResult` si `LAI_VERIFIER_SIGNING_KEY` está
/// definida. Devuelve `Ok(None)` si la firma no está configurada (no es un
/// fallback silencioso: el llamador debe mostrar que no está firmado).
pub fn maybe_sign(
    result: &crate::verify_clean::VerificationResult,
) -> Result<Option<SignedArtifact>> {
    let Some(key_path) = std::env::var_os("LAI_VERIFIER_SIGNING_KEY") else {
        return Ok(None);
    };
    if key_path.is_empty() {
        return Ok(None);
    }
    let key = Path::new(&key_path);
    check_key_custody(key)?;
    let payload = serde_json::to_vec(result).context("serializando resultado para firmar")?;
    sign_payload(&payload, key).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write_key(dir: &Path) -> std::path::PathBuf {
        let (pkcs8, _) = generate_keypair().unwrap();
        let path = dir.join("verifier.key");
        std::fs::write(&path, pkcs8).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        path
    }

    #[cfg(unix)]
    #[test]
    fn custody_rejects_a_world_readable_key() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let (pkcs8, _) = generate_keypair().unwrap();
        let path = dir.path().join("k");
        std::fs::write(&path, pkcs8).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(
            check_key_custody(&path).is_err(),
            "una clave 0644 no debe aceptarse"
        );
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(check_key_custody(&path).is_ok());
    }

    #[test]
    fn custody_rejects_a_missing_key() {
        let dir = TempDir::new().unwrap();
        assert!(check_key_custody(&dir.path().join("nope")).is_err());
    }

    #[test]
    fn signs_and_verifies_roundtrip() {
        let dir = TempDir::new().unwrap();
        let key = write_key(dir.path());
        let artifact = sign_payload(b"hello", &key).unwrap();
        verify_signed_artifact(&artifact).unwrap();
    }

    #[test]
    fn tampering_the_payload_invalidates_the_signature() {
        let dir = TempDir::new().unwrap();
        let key = write_key(dir.path());
        let mut artifact = sign_payload(b"hello", &key).unwrap();
        artifact.payload = "hello!".to_string();
        assert!(verify_signed_artifact(&artifact).is_err());
    }

    #[test]
    fn a_different_key_does_not_verify() {
        let dir = TempDir::new().unwrap();
        let key_a = write_key(dir.path());
        let (pkcs8_b, _) = generate_keypair().unwrap();
        let key_b = dir.path().join("b.key");
        std::fs::write(&key_b, pkcs8_b).unwrap();
        let mut artifact = sign_payload(b"hello", &key_a).unwrap();
        let other = sign_payload(b"hello", &key_b).unwrap();
        artifact.public_key_hex = other.public_key_hex;
        assert!(verify_signed_artifact(&artifact).is_err());
    }
}
