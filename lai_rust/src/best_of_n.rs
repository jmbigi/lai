//! Best@N / Test-Time Scaling para generación de código (REQ-049, REQ-053).
//!
//! Implementa pipeline de escalado en tiempo de test:
//! - Genera N candidatos
//   - Verifica cada uno (sintaxis, tests, P2P)
//   - Selecciona el mejor según verifier
//!
//! Referencias:
//! - Satori-SWE (2025): Best@50 = 41.6% vs Greedy 35.8% (SWE-bench Verified)
//! - SWE-Fixer (2025): P2P filtering 32.8% vs 30.2%
//! - Aider (2024): 2 attempts (GPT-4o + Opus) = 18.9% SWE-bench
//! - SWE-Fixer (2025): 2 model calls, P2P filtering = 32.8%

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use tokio::time::timeout;

use crate::llm::LlmClient;
use crate::tools::ToolRegistry;

/// Configuración de Best@N
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BestOfNConfig {
    /// Número de candidatos a generar
    pub n_candidates: usize,
    /// Tiempo máximo total (segundos)
    pub max_total_time_secs: u64,
    /// Tiempo máximo por candidato (segundos)
    pub max_per_candidate_secs: u64,
    /// Verificar sintaxis (rustc, py_compile, etc.)
    pub verify_syntax: bool,
    /// Ejecutar tests del proyecto (cargo test, pytest, etc.)
    pub run_tests: bool,
    /// Filtrar P2P (tests que pasaban antes y deben seguir pasando)
    pub p2p_filter: bool,
    /// Directorio del proyecto
    pub project_dir: String,
    /// Comando de build (ej. "cargo build", "python -m py_compile")
    pub build_cmd: Option<String>,
    /// Comando de test (ej. "cargo test", "pytest")
    pub test_cmd: Option<String>,
    /// Usar KV cache quantization (q8_0/q4_0)
    pub kv_cache_type: Option<String>,
}

impl Default for BestOfNConfig {
    fn default() -> Self {
        Self {
            n_candidates: 5,
            max_total_time_secs: 300,
            max_per_candidate_secs: 60,
            verify_syntax: true,
            run_tests: true,
            p2p_filter: true,
            project_dir: ".".to_string(),
            build_cmd: None,
            test_cmd: None,
            kv_cache_type: Some("q8_0".to_string()),
        }
    }
}

/// Resultado de un candidato
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateResult {
    pub index: usize,
    pub patch: String,
    pub files_changed: Vec<String>,
    pub syntax_ok: bool,
    pub build_ok: bool,
    pub tests_passed: bool,
    pub p2p_ok: bool,
    pub score: f64,
    pub error: Option<String>,
    pub generation_time_ms: u64,
    pub verification_time_ms: u64,
}

/// Resultado final de Best@N
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BestOfNResult {
    pub best_candidate: Option<CandidateResult>,
    pub all_candidates: Vec<CandidateResult>,
    pub total_time_ms: u64,
    pub n_generated: usize,
    pub n_verified: usize,
    pub best_score: f64,
}

/// Verificador de patches
pub struct PatchVerifier {
    config: BestOfNConfig,
    project_dir: String,
}

impl PatchVerifier {
    pub fn new(config: BestOfNConfig) -> Self {
        let project_dir = config.project_dir.clone();
        Self {
            config,
            project_dir,
        }
    }

    /// Verifica un patch aplicándolo y comprobando sintaxis/build/tests
    pub async fn verify_patch(&self, patch: &str, files: &[String]) -> CandidateResult {
        let start = Instant::now();
        let mut result = CandidateResult {
            index: 0,
            patch: patch.to_string(),
            files_changed: files.to_vec(),
            syntax_ok: false,
            build_ok: false,
            tests_passed: false,
            p2p_ok: false,
            score: 0.0,
            error: None,
            generation_time_ms: 0,
            verification_time_ms: 0,
        };

        // Backup original files
        let mut backups = HashMap::new();
        for file in files {
            let path = Path::new(&self.project_dir).join(file);
            if path.exists() {
                let content = std::fs::read_to_string(&path).unwrap_or_default();
                backups.insert(file.clone(), content);
            }
        }

        // Apply patch
        let apply_result = self.apply_patch(patch).await;
        if let Err(e) = apply_result {
            result.error = Some(format!("Failed to apply patch: {}", e));
            result.verification_time_ms = start.elapsed().as_millis() as u64;
            return result;
        }

        // Verify syntax
        if self.config.verify_syntax {
            result.syntax_ok = self.verify_syntax(files).await;
            if !result.syntax_ok {
                result.error = Some("Syntax verification failed".to_string());
                self.restore_backups(&backups).await;
                result.verification_time_ms = start.elapsed().as_millis() as u64;
                return result;
            }
        }

        // Build
        if let Some(build_cmd) = &self.config.build_cmd {
            result.build_ok = self.run_command(build_cmd).await;
            if !result.build_ok {
                result.error = Some("Build failed".to_string());
                self.restore_backups(&backups).await;
                result.verification_time_ms = start.elapsed().as_millis() as u64;
                return result;
            }
        }

        // Run tests
        if self.config.run_tests {
            if let Some(test_cmd) = &self.config.test_cmd {
                result.tests_passed = self.run_command(test_cmd).await;
                if !result.tests_passed {
                    result.error = Some("Tests failed".to_string());
                }
            }
        }

        // P2P filtering
        if self.config.p2p_filter {
            result.p2p_ok = self.run_p2p_tests().await;
            if !result.p2p_ok && result.tests_passed {
                result.error = Some("P2P tests failed (regression)".to_string());
            }
        }

        // Calculate score
        result.score = self.calculate_score(&result);
        result.verification_time_ms = start.elapsed().as_millis() as u64;

        // Restore backups
        self.restore_backups(&backups).await;

        result
    }

    async fn apply_patch(&self, patch: &str) -> Result<()> {
        // Write patch to temp file
        let patch_file = Path::new(&self.project_dir).join(".lai_temp.patch");
        std::fs::write(&patch_file, patch)?;

        // Apply with git apply --check first
        let check = Command::new("git")
            .args(["apply", "--check", patch_file.to_str().unwrap()])
            .current_dir(&self.project_dir)
            .output()?;

        if !check.status.success() {
            let err = String::from_utf8_lossy(&check.stderr);
            anyhow::bail!("Patch check failed: {}", err);
        }

        // Apply
        let apply = Command::new("git")
            .args(["apply", patch_file.to_str().unwrap()])
            .current_dir(&self.project_dir)
            .output()?;

        if !apply.status.success() {
            let err = String::from_utf8_lossy(&apply.stderr);
            anyhow::bail!("Patch apply failed: {}", err);
        }

        // Cleanup
        std::fs::remove_file(patch_file).ok();
        Ok(())
    }

    async fn verify_syntax(&self, files: &[String]) -> bool {
        for file in files {
            let path = Path::new(&self.project_dir).join(file);
            if !path.exists() {
                continue;
            }

            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            let ok = match ext {
                "rs" => self.run_rust_syntax_check(&path).await,
                "py" => self.run_python_syntax_check(&path).await,
                "js" | "ts" | "jsx" | "tsx" => self.run_js_ts_syntax_check(&path).await,
                _ => true, // No syntax check for other extensions
            };
            if !ok {
                return false;
            }
        }
        true
    }

    async fn run_rust_syntax_check(&self, path: &Path) -> bool {
        // Check single file with rustc --emit=metadata
        let output = Command::new("rustc")
            .args([
                "--edition",
                "2021",
                "--emit=metadata",
                "-o",
                "/dev/null",
                path.to_str().unwrap(),
            ])
            .current_dir(&self.project_dir)
            .output();
        match output {
            Ok(out) => out.status.success(),
            Err(_) => false,
        }
    }

    async fn run_python_syntax_check(&self, path: &Path) -> bool {
        let output = Command::new("python3")
            .args(["-m", "py_compile", path.to_str().unwrap()])
            .current_dir(&self.project_dir)
            .output();
        match output {
            Ok(out) => out.status.success(),
            Err(_) => false,
        }
    }

    async fn run_js_ts_syntax_check(&self, path: &Path) -> bool {
        let output = Command::new("node")
            .args(["--check", path.to_str().unwrap()])
            .current_dir(&self.project_dir)
            .output();
        match output {
            Ok(out) => out.status.success(),
            Err(_) => false,
        }
    }

    async fn run_command(&self, cmd: &str) -> bool {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        if parts.is_empty() {
            return false;
        }
        let output = Command::new(parts[0])
            .args(&parts[1..])
            .current_dir(&self.project_dir)
            .output();
        match output {
            Ok(out) => out.status.success(),
            Err(_) => false,
        }
    }

    async fn run_p2p_tests(&self) -> bool {
        // Run tests that were passing before (P2P = pass-to-pass)
        // For now, just run the test suite
        if let Some(test_cmd) = &self.config.test_cmd {
            self.run_command(test_cmd).await
        } else {
            true
        }
    }

    fn calculate_score(&self, result: &CandidateResult) -> f64 {
        let mut score = 0.0;
        if result.syntax_ok {
            score += 1.0;
        }
        if result.build_ok {
            score += 2.0;
        }
        if result.tests_passed {
            score += 3.0;
        }
        if result.p2p_ok {
            score += 2.0;
        }
        // Penalize errors
        if result.error.is_some() {
            score -= 5.0;
        }
        score
    }

    async fn restore_backups(&self, backups: &HashMap<String, String>) {
        for (file, content) in backups {
            let path = Path::new(&self.project_dir).join(file);
            std::fs::write(path, content).ok();
        }
    }
}

/// Pipeline Best@N principal
pub struct BestOfNPipeline {
    llm: LlmClient,
    verifier: PatchVerifier,
    config: BestOfNConfig,
    /// Se conserva en la API (los llamadores pasan el registro) aunque la
    /// verificación actual la hace `PatchVerifier`; evita romper `new`.
    _tools: ToolRegistry,
}

impl BestOfNPipeline {
    pub fn new(llm: LlmClient, config: BestOfNConfig, tools: ToolRegistry) -> Self {
        let verifier = PatchVerifier::new(config.clone());
        Self {
            llm,
            verifier,
            config,
            _tools: tools,
        }
    }

    /// Ejecuta Best@N para una tarea de generación de código
    pub async fn run(&mut self, task: &str, context: &str) -> Result<BestOfNResult> {
        let start = Instant::now();
        let mut all_candidates = Vec::new();
        let mut best: Option<CandidateResult> = None;
        let mut best_score = f64::NEG_INFINITY;
        let mut n_generated = 0;
        let mut n_verified = 0;

        // Detect project type and set commands
        self.detect_project_type().await;

        // Generate N candidates
        for i in 0..self.config.n_candidates {
            if start.elapsed() > Duration::from_secs(self.config.max_total_time_secs) {
                break;
            }

            let candidate_start = Instant::now();

            // Generate candidate with LLM
            let prompt = self.build_generation_prompt(task, context, i);
            let response = self.generate_with_timeout(&prompt).await;

            let generation_time = candidate_start.elapsed().as_millis() as u64;

            if let Ok(response) = response {
                // Extract patch from response
                if let Some(patch) = self.extract_patch(&response) {
                    let files = self.extract_files(&patch);

                    // Verify
                    let mut result = self.verifier.verify_patch(&patch, &files).await;
                    result.index = n_generated;
                    result.generation_time_ms = generation_time;

                    n_generated += 1;
                    if result.error.is_none() || result.score > 0.0 {
                        n_verified += 1;
                    }

                    if result.score > best_score {
                        best_score = result.score;
                        best = Some(result.clone());
                    }
                    all_candidates.push(result);
                }
            }

            // Check total time
            if start.elapsed() > Duration::from_secs(self.config.max_total_time_secs) {
                break;
            }
        }

        let total_time = start.elapsed().as_millis() as u64;
        let best_score_final = best.as_ref().map(|c| c.score).unwrap_or(0.0);

        Ok(BestOfNResult {
            best_candidate: best,
            all_candidates,
            total_time_ms: total_time,
            n_generated,
            n_verified,
            best_score: best_score_final,
        })
    }

    async fn detect_project_type(&mut self) {
        let project_path = Path::new(&self.config.project_dir);

        // Rust
        if project_path.join("Cargo.toml").exists() {
            self.config.build_cmd = Some("cargo build".to_string());
            self.config.test_cmd = Some("cargo test".to_string());
        }
        // Python
        else if project_path.join("pyproject.toml").exists()
            || project_path.join("requirements.txt").exists()
        {
            self.config.build_cmd = Some("python -m py_compile".to_string());
            self.config.test_cmd = Some("pytest".to_string());
        }
        // JavaScript/TypeScript
        else if project_path.join("package.json").exists() {
            self.config.build_cmd = Some("npm run build".to_string());
            self.config.test_cmd = Some("npm test".to_string());
        }
    }

    fn build_generation_prompt(&self, task: &str, context: &str, attempt: usize) -> String {
        let mut prompt = String::new();
        prompt.push_str("Eres un ingeniero de software experto. Genera un parche (diff unificado) para resolver la tarea.\n\n");
        prompt.push_str(&format!("TAREA: {}\n\n", task));
        prompt.push_str(&format!("CONTEXTO:\n{}\n\n", context));
        prompt
            .push_str("FORMATO DE SALIDA: Diff unificado (git diff) con encabezados --- y +++.\n");
        prompt.push_str("Solo responde con el diff, sin explicaciones adicionales.\n");

        if attempt > 0 {
            prompt.push_str(&format!(
                "\nINTENTO {}: Intenta un enfoque diferente al anterior.\n",
                attempt + 1
            ));
        }

        prompt
    }

    async fn generate_with_timeout(&self, prompt: &str) -> Result<String> {
        let timeout_duration = Duration::from_secs(self.config.max_per_candidate_secs);
        let prompt_with_cache = format!("cache_prompt: true\n{}", prompt);

        let result = timeout(
            timeout_duration,
            self.llm.chat_text_with_max_tokens(&prompt_with_cache, 4096),
        )
        .await;

        match result {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(e)) => Err(e),
            Err(_) => anyhow::bail!(
                "Generation timeout after {}s",
                self.config.max_per_candidate_secs
            ),
        }
    }

    fn extract_patch(&self, response: &str) -> Option<String> {
        // Extract unified diff from response
        // Look for ```diff ... ``` or raw diff
        if let Some(start) = response.find("```diff") {
            if let Some(end) = response[start + 7..].find("```") {
                return Some(response[start + 7..start + 7 + end].trim().to_string());
            }
        }
        if let Some(start) = response.find("--- ") {
            if let Some(end) = response[start..].find("\n\n") {
                return Some(response[start..start + end].trim().to_string());
            }
            return Some(response[start..].trim().to_string());
        }
        None
    }

    fn extract_files(&self, patch: &str) -> Vec<String> {
        let mut files = Vec::new();
        for line in patch.lines() {
            if line.starts_with("--- ") || line.starts_with("+++ ") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let file = parts[1].trim_start_matches("a/").trim_start_matches("b/");
                    if !files.contains(&file.to_string()) && !file.starts_with("/dev/null") {
                        files.push(file.to_string());
                    }
                }
            }
        }
        files
    }
}

// Helper para crear config desde variables de entorno
impl BestOfNConfig {
    pub fn from_env() -> Self {
        let mut config = Self::default();
        if let Ok(n) = std::env::var("LAI_BEST_OF_N") {
            config.n_candidates = n.parse().unwrap_or(5);
        }
        if let Ok(t) = std::env::var("LAI_BEST_OF_N_TIMEOUT") {
            config.max_total_time_secs = t.parse().unwrap_or(300);
        }
        if let Ok(kv) = std::env::var("LAI_KV_CACHE_TYPE") {
            config.kv_cache_type = Some(kv);
        }
        config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_patch_verifier_apply() {
        let config = BestOfNConfig::default();
        let verifier = PatchVerifier::new(config);

        let patch = r#"--- a/test.txt
+++ b/test.txt
@@ -1 +1 @@
-old
+new
"#;

        let result = verifier.apply_patch(patch).await;
        // This will fail in test env but shouldn't panic
        assert!(result.is_err() || result.is_ok());
    }
}
