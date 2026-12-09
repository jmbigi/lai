//! Tokenizador real para modelos locales (Regla 14 / Roadmap P1 #5).
//!
//! Reemplaza la estimación por caracteres (≈3 chars/token) con el tokenizador
//! exacto del modelo (HuggingFace tokenizers: BPE/Unigram/WordPiece).
//! Carga `tokenizer.json`, `tokenizer.model` o `vocab.json` desde el directorio
//! del modelo GGUF o desde `~/.config/lai/tokenizers/`.
//!
//! Uso (requiere feature `specialization`):
//! ```rust,ignore
//! let tk = LocalTokenizer::load_for_model("qwen2.5-coder:7b")?;
//! let count = tk.count("hola mundo");
//! ```
//!
//! Si no hay tokenizador local, cae a la estimación conservadora.

#[cfg(feature = "specialization")]
use tokenizers::{Encoding, Tokenizer};

#[cfg(feature = "specialization")]
use anyhow::{Context, Result};
#[cfg(feature = "specialization")]
use dirs;
#[cfg(feature = "specialization")]
use std::collections::HashMap;
#[cfg(feature = "specialization")]
use std::fs;
#[cfg(feature = "specialization")]
use std::path::{Path, PathBuf};
#[cfg(feature = "specialization")]
use std::sync::OnceLock;

/// Tokenizador local usando la librería HuggingFace tokenizers.
#[cfg(feature = "specialization")]
#[derive(Debug, Clone)]
pub struct LocalTokenizer {
    tokenizer: Tokenizer,
    model_name: String,
}

#[cfg(feature = "specialization")]
impl LocalTokenizer {
    /// Carga el tokenizador para un modelo.
    ///
    /// Busca en orden:
    /// 1. `~/.config/lai/tokenizers/<model_name>/tokenizer.json`
    /// 2. Directorio del modelo GGUF (si es path local): `tokenizer.json`, `tokenizer.model`, `vocab.json`
    /// 3. `~/.cache/huggingface/hub/models--*/snapshots/*/tokenizer.json`
    pub fn load_for_model(model_name: &str) -> Result<Self> {
        let paths = Self::find_tokenizer_paths(model_name)?;
        let tokenizer = Self::load_tokenizer(&paths)
            .with_context(|| format!("No se pudo cargar tokenizador para {model_name}"))?;
        Ok(Self {
            tokenizer,
            model_name: model_name.to_string(),
        })
    }

    /// Busca archivos de tokenizador para un modelo.
    fn find_tokenizer_paths(model_name: &str) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();

        // 1. Directorio de tokenizadores de LAI
        if let Some(config_dir) = dirs::config_dir() {
            let lai_tokenizers = config_dir.join("lai").join("tokenizers");
            let model_dir = lai_tokenizers.join(model_name.replace(':', "_").replace('/', "_"));
            for name in ["tokenizer.json", "tokenizer.model", "vocab.json"] {
                let p = model_dir.join(name);
                if p.exists() {
                    paths.push(p);
                }
            }
        }

        // 2. Si es un path local a un modelo GGUF, buscar en su directorio
        let model_path = Path::new(model_name);
        if model_path.exists() && model_path.is_file() {
            if let Some(parent) = model_path.parent() {
                for name in ["tokenizer.json", "tokenizer.model", "vocab.json"] {
                    let p = parent.join(name);
                    if p.exists() {
                        paths.push(p);
                    }
                }
                // También buscar en directorio padre (para modelos en subdirectorios)
                if let Some(grandparent) = parent.parent() {
                    for name in ["tokenizer.json", "tokenizer.model", "vocab.json"] {
                        let p = grandparent.join(name);
                        if p.exists() {
                            paths.push(p);
                        }
                    }
                }
            }
        }

        // 3. Cache de HuggingFace
        if let Some(cache_dir) = dirs::cache_dir() {
            let hf_cache = cache_dir.join("huggingface").join("hub");
            if hf_cache.exists() {
                for entry in fs::read_dir(&hf_cache)? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("models--") && name.contains(&model_name.replace('/', "--"))
                    {
                        let snapshots = entry.path().join("snapshots");
                        if snapshots.exists() {
                            for snap_entry in fs::read_dir(&snapshots)? {
                                let snap = snap_entry?;
                                for tokenizer_name in
                                    ["tokenizer.json", "tokenizer.model", "vocab.json"]
                                {
                                    let p = snap.path().join(tokenizer_name);
                                    if p.exists() {
                                        paths.push(p);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if paths.is_empty() {
            anyhow::bail!(
                "No se encontró tokenizador para '{}'. Coloca tokenizer.json en ~/.config/lai/tokenizers/{}/",
                model_name,
                model_name.replace(':', "_").replace('/', "_")
            );
        }

        Ok(paths)
    }

    /// Carga el tokenizador desde una lista de paths (intenta cada uno).
    fn load_tokenizer(paths: &[PathBuf]) -> Result<Tokenizer> {
        let mut last_err = None;
        for path in paths {
            match Self::try_load_one(path) {
                Ok(tk) => return Ok(tk),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no paths provided")))
    }

    /// Intenta cargar un tokenizador desde un archivo.
    fn try_load_one(path: &Path) -> Result<Tokenizer> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        match ext {
            "json" => {
                // tokenizer.json (formato HuggingFace completo)
                let tk = Tokenizer::from_file(path)
                    .map_err(|e| anyhow::anyhow!("fallo cargando {}: {}", path.display(), e))?;
                Ok(tk)
            }
            "model" => {
                // tokenizer.model (SentencePiece) - intentar como JSON primero
                Tokenizer::from_file(path)
                    .map_err(|e| anyhow::anyhow!("fallo cargando {}: {}", path.display(), e))
            }
            _ => {
                // vocab.json - necesitaríamos merges.txt también para BPE
                // Por ahora solo soportamos tokenizer.json completo
                Err(anyhow::anyhow!("formato no soportado: {}", path.display()))
            }
        }
    }

    /// Cuenta tokens en un texto.
    pub fn count(&self, text: &str) -> usize {
        let encoding = self.tokenizer.encode(text, false).unwrap_or_default();
        encoding.get_ids().len()
    }

    /// Cuenta tokens en un chat (mensajes + tools).
    pub fn count_chat(
        &self,
        messages: &[crate::llm::Message],
        tools: &[crate::llm::ToolSchema],
    ) -> usize {
        let text = crate::session_budget::prompt_text(messages, tools);
        self.count(&text)
    }

    /// Codifica y devuelve los IDs de tokens.
    pub fn encode(&self, text: &str) -> Vec<u32> {
        self.tokenizer
            .encode(text, false)
            .map(|e| e.get_ids().to_vec())
            .unwrap_or_default()
    }

    /// Decodifica IDs de tokens a texto.
    pub fn decode(&self, ids: &[u32]) -> String {
        self.tokenizer.decode(ids, true).unwrap_or_default()
    }

    /// Obtiene el nombre del modelo.
    pub fn model_name(&self) -> &str {
        &self.model_name
    }
}

/// Caché global de tokenizadores cargados.
#[cfg(feature = "specialization")]
static TOKENIZER_CACHE: OnceLock<std::sync::Mutex<HashMap<String, LocalTokenizer>>> =
    OnceLock::new();

/// Obtiene o carga un tokenizador del caché.
#[cfg(feature = "specialization")]
pub fn get_or_load_tokenizer(model_name: &str) -> Result<LocalTokenizer> {
    let cache = TOKENIZER_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let mut guard = cache.lock().unwrap();
    if let Some(tk) = guard.get(model_name) {
        return Ok(tk.clone());
    }
    let tk = LocalTokenizer::load_for_model(model_name)?;
    guard.insert(model_name.to_string(), tk.clone());
    Ok(tk)
}

/// Cuenta tokens usando el tokenizador real si está disponible,
/// o cae a la estimación conservadora.
///
/// Esta es la función que deben usar `token_budget`, `token_audit`, etc.
pub fn count_tokens_real(model_name: &str, text: &str) -> usize {
    #[cfg(feature = "specialization")]
    {
        if let Ok(tk) = get_or_load_tokenizer(model_name) {
            return tk.count(text);
        }
    }
    // Fallback: estimación conservadora
    let _ = model_name; // unused without specialization feature
    crate::context_budget::estimate_tokens(text)
}

/// Cuenta tokens de un chat completo (mensajes + tools).
pub fn count_chat_tokens_real(
    model_name: &str,
    messages: &[crate::llm::Message],
    tools: &[crate::llm::ToolSchema],
) -> usize {
    #[cfg(feature = "specialization")]
    {
        if let Ok(tk) = get_or_load_tokenizer(model_name) {
            return tk.count_chat(messages, tools);
        }
    }
    let _ = model_name; // unused without specialization feature
    let text = crate::session_budget::prompt_text(messages, tools);
    crate::context_budget::estimate_tokens(&text)
}

/// Verifica si hay tokenizador real disponible para un modelo.
pub fn has_real_tokenizer(model_name: &str) -> bool {
    #[cfg(feature = "specialization")]
    {
        get_or_load_tokenizer(model_name).is_ok()
    }
    #[cfg(not(feature = "specialization"))]
    {
        let _ = model_name; // unused without specialization feature
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_tokens_is_conservative() {
        // La estimación debe ser <= tokens reales (para no sobreestimar presupuesto)
        // "hola mundo" = 2 palabras ≈ 2-3 tokens, estimación = 10/3+1 = 4
        let est = crate::context_budget::estimate_tokens("hola mundo");
        assert!(est >= 2, "estimación conservadora: {} >= 2", est);
    }

    #[test]
    fn count_tokens_real_falls_back() {
        // Sin feature specialization o sin tokenizador, debe caer a estimación
        let count = count_tokens_real("modelo_inexistente", "hola mundo");
        let est = crate::context_budget::estimate_tokens("hola mundo");
        assert_eq!(count, est);
    }
}
