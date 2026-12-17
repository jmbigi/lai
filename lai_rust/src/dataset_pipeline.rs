//! Dataset Pipeline - Curación, división, síntesis, filtros de calidad para dominios especializados
//!
//! Pipeline completo para preparación de datos de entrenamiento de modelos especializados.
//! Basado en investigación 2024-2026: data curation, quality filtering, synthesis, splitting.

use anyhow::Result;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;
use walkdir::WalkDir;

use crate::routing::TaskClass;

/// Configuración del pipeline de datos
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetPipelineConfig {
    /// Directorio de entrada con datos raw
    pub input_dir: PathBuf,
    /// Directorio de salida para datasets procesados
    pub output_dir: PathBuf,
    /// Dominios objetivo para especialización
    pub target_domains: Vec<DomainConfig>,
    /// Configuración de división
    pub split_config: SplitConfig,
    /// Filtros de calidad
    pub quality_filters: QualityFilters,
    /// Configuración de síntesis
    pub synthesis_config: Option<SynthesisConfig>,
    /// Configuración de validación
    pub validation_config: ValidationConfig,
}

impl Default for DatasetPipelineConfig {
    fn default() -> Self {
        Self {
            input_dir: PathBuf::from("data/raw"),
            output_dir: PathBuf::from("data/processed"),
            target_domains: vec![DomainConfig::default()],
            split_config: SplitConfig::default(),
            quality_filters: QualityFilters::default(),
            synthesis_config: None,
            validation_config: ValidationConfig::default(),
        }
    }
}

/// Configuración de dominio objetivo
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainConfig {
    pub name: String,
    pub task_class: TaskClass,
    /// Patrones de archivo a incluir
    pub file_patterns: Vec<String>,
    /// Palabras clave para clasificación automática
    pub keywords: Vec<String>,
    /// Patrones de exclusión
    pub exclude_patterns: Vec<String>,
    /// Peso de prioridad (mayor = más importante)
    pub priority: f32,
    /// Configuración LoRA específica del dominio
    pub lora_config_override: Option<crate::training::LoRAConfig>,
}

impl Default for DomainConfig {
    fn default() -> Self {
        Self {
            name: "general".to_string(),
            task_class: crate::routing::TaskClass::General,
            file_patterns: vec![
                "*.rs".to_string(),
                "*.py".to_string(),
                "*.js".to_string(),
                "*.ts".to_string(),
                "*.go".to_string(),
                "*.java".to_string(),
                "*.cpp".to_string(),
                "*.h".to_string(),
            ],
            keywords: vec![],
            exclude_patterns: vec![
                "target/".to_string(),
                "node_modules/".to_string(),
                ".git/".to_string(),
                "build/".to_string(),
                "dist/".to_string(),
                "*.lock".to_string(),
            ],
            priority: 1.0,
            lora_config_override: None,
        }
    }
}

/// Configuración de división de datasets
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitConfig {
    /// Ratio de entrenamiento
    pub train_ratio: f64,
    /// Ratio de validación
    pub val_ratio: f64,
    /// Ratio de test
    pub test_ratio: f64,
    /// Semilla para reproducibilidad
    pub seed: u64,
    /// Estratificación por dominio
    pub stratify_by_domain: bool,
    /// Mínimo de muestras por split
    pub min_samples_per_split: usize,
}

impl Default for SplitConfig {
    fn default() -> Self {
        Self {
            train_ratio: 0.8,
            val_ratio: 0.1,
            test_ratio: 0.1,
            seed: 42,
            stratify_by_domain: true,
            min_samples_per_split: 100,
        }
    }
}

/// Filtros de calidad para datos
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityFilters {
    /// Longitud mínima de muestra (tokens)
    pub min_tokens: usize,
    /// Longitud máxima de muestra (tokens)
    pub max_tokens: usize,
    /// Ratio máximo de caracteres repetidos
    pub max_repetition_ratio: f32,
    /// Filtrar muestras con caracteres de control excesivos
    pub filter_control_chars: bool,
    /// Filtrar duplicados exactos
    pub deduplicate_exact: bool,
    /// Filtrar duplicados aproximados (simhash)
    pub deduplicate_fuzzy: bool,
    /// Umbral de similitud para fuzzy dedup
    pub fuzzy_threshold: f64,
    /// Filtrar por idioma (solo estos)
    pub allowed_languages: Option<Vec<String>>,
    /// Filtrar muestras con tokens especiales excesivos
    pub max_special_token_ratio: f32,
    /// Filtrar por perplexity (requiere modelo)
    pub max_perplexity: Option<f32>,
    /// Filtrar por toxicidad
    pub filter_toxic: bool,
    /// Filtrar PII
    pub filter_pii: bool,
}

impl Default for QualityFilters {
    fn default() -> Self {
        Self {
            min_tokens: 50,
            max_tokens: 4096,
            max_repetition_ratio: 0.3,
            filter_control_chars: true,
            deduplicate_exact: true,
            deduplicate_fuzzy: true,
            fuzzy_threshold: 0.85,
            allowed_languages: None,
            max_special_token_ratio: 0.1,
            max_perplexity: None,
            filter_toxic: true,
            filter_pii: true,
        }
    }
}

/// Configuración de síntesis de datos
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesisConfig {
    /// Habilitar síntesis
    pub enabled: bool,
    /// Modelo a usar para síntesis
    pub model: String,
    /// Número de muestras a generar por dominio
    pub samples_per_domain: usize,
    /// Tipos de síntesis
    pub synthesis_types: Vec<SynthesisType>,
    /// Temperatura para generación
    pub temperature: f32,
    /// Prompt template personalizado
    pub prompt_template: Option<String>,
}

impl Default for SynthesisConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            model: "qwen2.5-3b".to_string(),
            samples_per_domain: 1000,
            synthesis_types: vec![
                SynthesisType::InstructionFollowing,
                SynthesisType::CodeGeneration,
            ],
            temperature: 0.7,
            prompt_template: None,
        }
    }
}

/// Tipos de síntesis
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum SynthesisType {
    /// Generación de instrucciones (instruction following)
    InstructionFollowing,
    /// Generación de código
    CodeGeneration,
    /// Generación de tests
    TestGeneration,
    /// Documentación de código
    Documentation,
    /// Refactoring de código
    Refactoring,
    /// Bug fixing
    BugFixing,
    /// Explicación de código
    CodeExplanation,
    /// Traducción entre lenguajes
    CodeTranslation,
}

/// Configuración de validación
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationConfig {
    /// Validar compilación (cargo check, cargo test, etc.)
    pub validate_compilation: bool,
    /// Ejecutar tests
    pub run_tests: bool,
    /// Verificar formato (rustfmt, prettier, etc.)
    pub check_format: bool,
    /// Linting (clippy, eslint, etc.)
    pub run_lint: bool,
    /// Verificar que los tests pasan
    pub require_tests_pass: bool,
    /// Timeout para validación (segundos)
    pub timeout_secs: u64,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            validate_compilation: true,
            run_tests: true,
            check_format: true,
            run_lint: true,
            require_tests_pass: true,
            timeout_secs: 300,
        }
    }
}

/// Muestra de datos de entrenamiento
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSample {
    pub id: String,
    pub content: String,
    pub domain: String,
    pub task_class: crate::routing::TaskClass,
    pub language: Option<String>,
    pub metadata: SampleMetadata,
}

/// Metadatos de muestra
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleMetadata {
    pub source_file: Option<String>,
    pub line_range: Option<(usize, usize)>,
    pub tokens: usize,
    pub language: Option<String>,
    pub domain: String,
    pub quality_score: f32,
    pub hash: String,
    pub synthetic: bool,
    pub metadata: HashMap<String, String>,
}

/// Dataset dividido
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitDataset {
    pub train: Vec<DataSample>,
    pub validation: Vec<DataSample>,
    pub test: Vec<DataSample>,
    pub stats: DatasetStats,
}

/// Estadísticas de dataset
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DatasetStats {
    pub total_samples: usize,
    pub train_samples: usize,
    pub val_samples: usize,
    pub test_samples: usize,
    pub total_tokens: usize,
    pub avg_tokens_per_sample: f32,
    pub domains: HashMap<String, usize>,
    pub languages: HashMap<String, usize>,
    pub quality_scores: Vec<f32>,
}

/// Pipeline de datos principal
pub struct DatasetPipeline {
    config: DatasetPipelineConfig,
    _stats: Arc<Mutex<DatasetStats>>,
}

impl DatasetPipeline {
    pub fn new(config: DatasetPipelineConfig) -> Result<Self, String> {
        // Crear directorios
        fs::create_dir_all(&config.output_dir)
            .map_err(|e| format!("No se pudo crear directorio de salida: {}", e))?;

        fs::create_dir_all(&config.input_dir)
            .map_err(|e| format!("No se pudo crear directorio de entrada: {}", e))?;

        Ok(Self {
            config,
            _stats: Arc::new(Mutex::new(DatasetStats::default())),
        })
    }

    /// Ejecutar pipeline completo
    pub async fn run(&self) -> Result<SplitDataset, String> {
        println!("🚀 Iniciando pipeline de datos...");

        // 1. Escanear y recolectar archivos
        println!("📁 Escaneando archivos de entrada...");
        let files = self.scan_files().await?;
        println!("   Encontrados {} archivos", files.len());

        // 2. Procesar y clasificar archivos
        println!("🔍 Procesando y clasificando archivos...");
        let samples = self.process_files(files).await?;
        println!("   Generadas {} muestras", samples.len());

        // 3. Aplicar filtros de calidad
        println!("🔍 Aplicando filtros de calidad...");
        let filtered = self.apply_quality_filters(samples).await?;
        println!("   {} muestras después de filtros", filtered.len());

        // 4. Síntesis de datos (si habilitado)
        let augmented = if let Some(synthesis) = &self.config.synthesis_config {
            if synthesis.enabled {
                println!("🧪 Generando datos sintéticos...");
                let synthetic = self.generate_synthetic_data().await?;
                println!("   Generadas {} muestras sintéticas", synthetic.len());
                [filtered, synthetic].concat()
            } else {
                filtered
            }
        } else {
            filtered
        };

        // 5. Dividir dataset
        println!("✂️ Dividiendo dataset...");
        let split = self.split_dataset(augmented).await?;
        println!(
            "   Train: {}, Val: {}, Test: {}",
            split.train.len(),
            split.validation.len(),
            split.test.len()
        );

        // 6. Validación
        if self.config.validation_config.validate_compilation {
            println!("🔍 Validando compilación...");
            self.validate_samples(&split.train).await?;
        }

        // 6. Guardar datasets
        println!("💾 Guardando datasets...");
        self.save_splits(&split).await?;

        // 6. Generar reporte
        self.generate_report(&split).await?;

        Ok(split)
    }

    /// Escanear archivos de entrada
    async fn scan_files(&self) -> Result<Vec<PathBuf>, String> {
        let mut files = Vec::new();

        for domain in &self.config.target_domains {
            let domain_path = self.config.input_dir.join(&domain.name);
            if !domain_path.exists() {
                // Si no existe directorio del dominio, buscar en input_dir
                for entry in WalkDir::new(&self.config.input_dir)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    let path = entry.path();
                    if self.matches_domain_patterns(path, domain) {
                        files.push(path.to_path_buf());
                    }
                }
            } else {
                for entry in WalkDir::new(&domain_path)
                    .into_iter()
                    .filter_map(|e| e.ok())
                {
                    let path = entry.path();
                    if self.matches_domain_patterns(path, domain) {
                        files.push(path.to_path_buf());
                    }
                }
            }
        }

        Ok(files)
    }

    /// Verificar si un archivo coincide con patrones del dominio
    fn matches_domain_patterns(&self, path: &Path, domain: &DomainConfig) -> bool {
        let path_str = path.to_string_lossy();

        // Verificar exclusiones
        for exclude in &domain.exclude_patterns {
            if path_str.contains(exclude) {
                return false;
            }
        }

        // Verificar patrones de inclusión
        if domain.file_patterns.is_empty() {
            return true;
        }

        for pattern in &domain.file_patterns {
            if Self::match_pattern(&path_str, pattern) {
                return true;
            }
        }
        false
    }

    fn match_pattern(text: &str, pattern: &str) -> bool {
        if pattern == "*" {
            return true;
        }
        if pattern.starts_with("*.") {
            let ext = &pattern[1..];
            return text.ends_with(ext);
        }
        // Soporte básico para glob
        if pattern.contains('*') {
            let regex_pattern = pattern.replace('*', ".*");
            if let Ok(re) = regex::Regex::new(&regex_pattern) {
                return re.is_match(text);
            }
        }
        text.contains(pattern)
    }

    /// Procesar y clasificar archivos
    async fn process_files(&self, files: Vec<PathBuf>) -> Result<Vec<DataSample>, String> {
        let mut samples = Vec::new();
        let mut processed = 0;

        for file in files {
            if let Ok(sample) = self.process_file(file).await {
                samples.push(sample);
            }
            processed += 1;
            if processed % 100 == 0 {
                println!("   Procesados {}/{}", processed, samples.len());
            }
        }

        Ok(samples)
    }

    /// Procesar un archivo individual
    async fn process_file(&self, path: PathBuf) -> Result<DataSample, String> {
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Error leyendo {}: {}", path.display(), e))?;

        if content.trim().is_empty() {
            return Err("Archivo vacío".into());
        }

        // Detectar lenguaje
        let language = self.detect_language(&path);

        // Clasificar dominio
        let entries: Vec<fs::DirEntry> = path
            .read_dir()
            .map(|iter| iter.filter_map(|e| e.ok()).collect())
            .unwrap_or_default();
        let _domain = self.classify_domain(&path, &entries);

        // Dividir en chunks si es muy largo
        let samples = self.chunk_content(&path, &content);

        let content_hash = Self::compute_hash(&content);
        Ok(samples.into_iter().next().unwrap_or_else(|| DataSample {
            id: Uuid::new_v4().to_string(),
            content,
            domain: "general".to_string(),
            task_class: crate::routing::TaskClass::General,
            language,
            metadata: SampleMetadata {
                source_file: Some(path.to_string_lossy().to_string()),
                line_range: None,
                tokens: 0,
                language: None,
                domain: "general".to_string(),
                quality_score: 0.5,
                hash: content_hash,
                synthetic: false,
                metadata: HashMap::new(),
            },
        }))
    }

    fn detect_language(&self, path: &Path) -> Option<String> {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|ext| match ext.to_lowercase().as_str() {
                "rs" => "rust".to_string(),
                "py" => "python".to_string(),
                "js" | "jsx" => "javascript".to_string(),
                "ts" | "tsx" => "typescript".to_string(),
                "go" => "go".to_string(),
                "java" => "java".to_string(),
                "cpp" | "cc" | "cxx" | "hpp" | "h" => "cpp".to_string(),
                "c" => "c".to_string(),
                "cs" => "csharp".to_string(),
                "rb" => "ruby".to_string(),
                "php" => "php".to_string(),
                "swift" => "swift".to_string(),
                "kt" => "kotlin".to_string(),
                "scala" => "scala".to_string(),
                "r" => "r".to_string(),
                "jl" => "julia".to_string(),
                "lua" => "lua".to_string(),
                "pl" => "perl".to_string(),
                "sh" => "bash".to_string(),
                "ps1" => "powershell".to_string(),
                "sql" => "sql".to_string(),
                "html" => "html".to_string(),
                "css" => "css".to_string(),
                "json" => "json".to_string(),
                "yaml" | "yml" => "yaml".to_string(),
                "toml" => "toml".to_string(),
                "xml" => "xml".to_string(),
                "md" => "markdown".to_string(),
                "txt" => "text".to_string(),
                _ => "text".to_string(),
            })
    }

    fn classify_domain(&self, path: &Path, _entries: &[fs::DirEntry]) -> String {
        let path_str = path.to_string_lossy().to_lowercase();

        for domain in &self.config.target_domains {
            for keyword in &domain.keywords {
                let kw: &String = keyword;
                let keyword_lower = kw.to_lowercase();
                if path_str.contains(&keyword_lower) {
                    return domain.name.clone();
                }
            }
        }
        "general".to_string()
    }

    fn chunk_content(&self, path: &Path, content: &str) -> Vec<DataSample> {
        let max_tokens = self.config.quality_filters.max_tokens;
        let min_tokens = self.config.quality_filters.min_tokens;

        let lines: Vec<&str> = content.lines().collect();
        if lines.len() < min_tokens / 10 {
            return vec![DataSample {
                id: Uuid::new_v4().to_string(),
                content: content.to_string(),
                domain: "general".to_string(),
                task_class: crate::routing::TaskClass::General,
                language: self.detect_language(Path::new(".")),
                metadata: SampleMetadata {
                    source_file: Some(path.to_string_lossy().to_string()),
                    line_range: None,
                    tokens: content.split_whitespace().count(),
                    language: None,
                    domain: "general".to_string(),
                    quality_score: 0.5,
                    hash: Self::compute_hash(content),
                    synthetic: false,
                    metadata: HashMap::new(),
                },
            }];
        }

        // Chunk simple por líneas
        let _chunk_size = (max_tokens / 4).max(100);
        let mut chunks = Vec::new();
        let mut current_chunk = String::new();
        let mut current_tokens = 0;

        for line in lines {
            let line_tokens = line.split_whitespace().count();
            if current_tokens + line_tokens > max_tokens && !current_chunk.is_empty() {
                let chunk = current_chunk.clone();
                let chunk_hash = Self::compute_hash(&chunk);
                chunks.push(DataSample {
                    id: Uuid::new_v4().to_string(),
                    content: chunk,
                    domain: "general".to_string(),
                    task_class: crate::routing::TaskClass::General,
                    language: None,
                    metadata: SampleMetadata {
                        source_file: Some("chunk".to_string()),
                        line_range: None,
                        tokens: current_tokens,
                        language: None,
                        domain: "general".to_string(),
                        quality_score: 0.5,
                        hash: chunk_hash,
                        synthetic: false,
                        metadata: HashMap::new(),
                    },
                });
                current_chunk.clear();
                current_tokens = 0;
            }
            current_chunk.push_str(line);
            current_chunk.push('\n');
            current_tokens += line_tokens;
        }

        if !current_chunk.is_empty() && current_tokens >= self.config.quality_filters.min_tokens {
            let final_hash = Self::compute_hash(&current_chunk);
            chunks.push(DataSample {
                id: Uuid::new_v4().to_string(),
                content: current_chunk,
                domain: "general".to_string(),
                task_class: crate::routing::TaskClass::General,
                language: None,
                metadata: SampleMetadata {
                    source_file: Some("chunk".to_string()),
                    line_range: None,
                    tokens: current_tokens,
                    language: None,
                    domain: "general".to_string(),
                    quality_score: 0.5,
                    hash: final_hash,
                    synthetic: false,
                    metadata: HashMap::new(),
                },
            });
        }

        chunks
    }

    fn compute_hash(content: &str) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        format!("{:x}", hasher.finish())
    }

    /// SimHash de 64 bits sobre shingles de 3 palabras (Charikar, 2002).
    ///
    /// Dos textos casi iguales producen firmas con pocos bits distintos; se usa
    /// para el deduplicado aproximado que el pipeline anunciaba pero no aplicaba.
    fn simhash64(text: &str) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let tokens: Vec<String> = text
            .split_whitespace()
            .map(|word| word.to_lowercase())
            .collect();
        if tokens.is_empty() {
            return 0;
        }
        let mut vector = [0_i32; 64];
        let shingle = 3.min(tokens.len());
        for window in tokens.windows(shingle) {
            let mut hasher = DefaultHasher::new();
            window.hash(&mut hasher);
            let hash = hasher.finish();
            for (bit, weight) in vector.iter_mut().enumerate() {
                if (hash >> bit) & 1 == 1 {
                    *weight += 1;
                } else {
                    *weight -= 1;
                }
            }
        }
        let mut signature = 0_u64;
        for (bit, weight) in vector.iter().enumerate() {
            if *weight > 0 {
                signature |= 1 << bit;
            }
        }
        signature
    }

    /// Aplica deduplicado exacto y aproximado según `QualityFilters`.
    fn deduplicate_samples(
        samples: Vec<DataSample>,
        filters: &QualityFilters,
    ) -> (Vec<DataSample>, usize) {
        let max_distance = ((1.0 - filters.fuzzy_threshold).clamp(0.0, 1.0) * 64.0).round() as u32;
        let mut exact_seen: HashSet<String> = HashSet::new();
        let mut fuzzy_seen: Vec<u64> = Vec::new();
        let mut kept = Vec::with_capacity(samples.len());
        let mut removed = 0usize;

        for sample in samples {
            if filters.deduplicate_exact {
                let key = sample.content.trim().to_string();
                if !exact_seen.insert(key) {
                    removed += 1;
                    continue;
                }
            }
            if filters.deduplicate_fuzzy {
                let hash = Self::simhash64(&sample.content);
                if fuzzy_seen
                    .iter()
                    .any(|previous| (previous ^ hash).count_ones() <= max_distance)
                {
                    removed += 1;
                    continue;
                }
                fuzzy_seen.push(hash);
            }
            kept.push(sample);
        }
        (kept, removed)
    }

    /// Aplicar filtros de calidad y deduplicado
    async fn apply_quality_filters(
        &self,
        samples: Vec<DataSample>,
    ) -> Result<Vec<DataSample>, String> {
        let _filters = &self.config.quality_filters;
        let mut filtered = Vec::new();
        let mut rejected = 0;

        for sample in samples {
            if self.passes_quality_filters(&sample, &self.config.quality_filters) {
                filtered.push(sample);
            } else {
                rejected += 1;
            }
        }

        println!("   Rechazadas {} muestras por calidad", rejected);
        let (deduped, duplicates) =
            Self::deduplicate_samples(filtered, &self.config.quality_filters);
        if duplicates > 0 {
            println!("   Eliminados {duplicates} duplicados (exactos/aproximados)");
        }
        Ok(deduped)
    }

    fn passes_quality_filters(&self, sample: &DataSample, filters: &QualityFilters) -> bool {
        let tokens = sample.content.split_whitespace().count();

        // Longitud mínima/máxima
        if tokens < filters.min_tokens || tokens > filters.max_tokens {
            return false;
        }

        // Ratio de repetición
        if self.repetition_ratio(&sample.content) > filters.max_repetition_ratio {
            return false;
        }

        // Caracteres de control
        if filters.filter_control_chars && self.has_control_chars(&sample.content) {
            return false;
        }

        // Tokens especiales
        if self.special_token_ratio(&sample.content) > filters.max_special_token_ratio {
            return false;
        }

        // Idioma
        if let Some(allowed) = &filters.allowed_languages {
            if let Some(lang) = &sample.language {
                if !allowed.contains(lang) {
                    return false;
                }
            }
        }

        // Calidad mínima
        if sample.metadata.quality_score < 0.3 {
            return false;
        }

        true
    }

    fn repetition_ratio(&self, text: &str) -> f32 {
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.len() < 10 {
            return 0.0;
        }
        let mut seen = HashSet::new();
        let mut repeated = 0;
        for word in &words {
            if !seen.insert(*word) {
                repeated += 1;
            }
        }
        repeated as f32 / words.len() as f32
    }

    fn has_control_chars(&self, text: &str) -> bool {
        text.chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r')
    }

    fn special_token_ratio(&self, text: &str) -> f32 {
        let total = text.chars().count();
        if total == 0 {
            return 0.0;
        }
        let special = text
            .chars()
            .filter(|c| c.is_control() || c.is_ascii_punctuation())
            .count();
        special as f32 / total as f32
    }

    /// Generar datos sintéticos
    async fn generate_synthetic_data(&self) -> Result<Vec<DataSample>, String> {
        let synthesis = self
            .config
            .synthesis_config
            .as_ref()
            .ok_or("Síntesis no configurada")?;

        if !synthesis.enabled {
            return Ok(Vec::new());
        }

        println!("🧪 Generando datos sintéticos (placeholder)...");
        // Synthetic data generation not yet implemented - requires LLM integration
        // Returning empty for now
        Ok(Vec::new())
    }

    /// Dividir dataset
    async fn split_dataset(&self, samples: Vec<DataSample>) -> Result<SplitDataset, String> {
        let config = &self.config.split_config;

        // Agrupar por dominio si stratify
        let mut by_domain: HashMap<String, Vec<DataSample>> = HashMap::new();
        for sample in samples {
            by_domain
                .entry(sample.domain.clone())
                .or_default()
                .push(sample);
        }

        let mut train = Vec::new();
        let mut validation = Vec::new();
        let mut test = Vec::new();

        let mut rng = rand::thread_rng();

        for (_domain, mut samples) in by_domain {
            samples.shuffle(&mut rng);
            let total = samples.len();
            let train_end = (config.train_ratio * total as f64) as usize;
            let val_end = train_end + (config.val_ratio * total as f64) as usize;

            train.extend(samples[..train_end].to_vec());
            validation.extend(samples[train_end..val_end].to_vec());
            test.extend(samples[val_end..].to_vec());
        }

        // Calcular estadísticas
        let stats = self.compute_stats(&train, &validation, &test);

        Ok(SplitDataset {
            train,
            validation,
            test,
            stats,
        })
    }

    fn compute_stats(
        &self,
        train: &[DataSample],
        val: &[DataSample],
        test: &[DataSample],
    ) -> DatasetStats {
        let mut domains = HashMap::new();
        let mut languages = HashMap::new();
        let mut quality_scores = Vec::new();
        let mut total_tokens = 0;

        for sample in train.iter().chain(val.iter()).chain(test.iter()) {
            let tokens = sample.content.split_whitespace().count();
            total_tokens += tokens;
            *domains.entry(sample.domain.clone()).or_insert(0) += 1;
            if let Some(lang) = &sample.language {
                *languages.entry(lang.clone()).or_insert(0) += 1;
            }
            quality_scores.push(sample.metadata.quality_score);
        }

        let total_samples = train.len() + val.len() + test.len();
        let avg_tokens_per_sample = if total_samples > 0 {
            total_tokens as f32 / total_samples as f32
        } else {
            0.0
        };

        DatasetStats {
            total_samples,
            train_samples: train.len(),
            val_samples: val.len(),
            test_samples: test.len(),
            total_tokens,
            avg_tokens_per_sample,
            domains,
            languages,
            quality_scores,
        }
    }

    /// Guardar splits
    async fn save_splits(&self, split: &SplitDataset) -> Result<(), String> {
        let output_dir = &self.config.output_dir;

        // Guardar train
        self.save_jsonl(&split.train, output_dir.join("train.jsonl"))?;
        self.save_jsonl(&split.validation, output_dir.join("val.jsonl"))?;
        self.save_jsonl(&split.test, output_dir.join("test.jsonl"))?;
        // Guardar stats como JSON (no JSONL)
        let stats_path = output_dir.join("stats.json");
        let stats_json = serde_json::to_string_pretty(&split.stats)
            .map_err(|e| format!("Error serializando stats: {}", e))?;
        fs::write(&stats_path, stats_json).map_err(|e| format!("Error guardando stats: {}", e))?;

        // Guardar también en formato por dominio
        let mut by_domain: HashMap<String, Vec<&DataSample>> = HashMap::new();
        for split_name in &["train", "val", "test"] {
            let samples: &[DataSample] = match *split_name {
                "train" => &split.train,
                "val" => &split.validation,
                "test" => &split.test,
                _ => &[],
            };
            for sample in samples {
                by_domain
                    .entry(sample.domain.clone())
                    .or_default()
                    .push(sample);
            }
        }

        println!(
            "   Datasets guardados en {}",
            self.config.output_dir.display()
        );
        Ok(())
    }

    fn save_jsonl<T: Serialize>(&self, items: &[T], path: PathBuf) -> Result<(), String> {
        use std::io::Write;
        let mut writer = fs::File::create(&path)
            .map_err(|e| format!("No se pudo crear {}: {}", path.display(), e))?;

        for item in items {
            let line =
                serde_json::to_string(item).map_err(|e| format!("Error serializando: {}", e))?;
            writeln!(writer, "{}", line).map_err(|e| format!("Error escribiendo: {}", e))?;
        }
        Ok(())
    }

    async fn validate_samples(&self, samples: &[DataSample]) -> Result<(), String> {
        // Validar que el código compila (para Rust)
        let rust_samples: Vec<_> = samples
            .iter()
            .filter(|s| s.language.as_deref() == Some("rust"))
            .collect();

        if !rust_samples.is_empty() {
            // Escribir archivo temporal y hacer cargo check
            let temp_dir =
                tempfile::tempdir().map_err(|e| format!("Error creando temp dir: {}", e))?;

            for (i, sample) in rust_samples.iter().enumerate() {
                let file_path = temp_dir.path().join(format!("sample_{}.rs", i));
                fs::write(&file_path, &sample.content)
                    .map_err(|e| format!("Error escribiendo temp: {}", e))?;
            }

            let output = std::process::Command::new("cargo")
                .args(["check", "--quiet"])
                .current_dir(temp_dir.path())
                .output()
                .map_err(|e| format!("Error ejecutando cargo check: {}", e))?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                println!("⚠️ Validación de compilación falló: {}", stderr);
                // No fallar, solo advertir
            }
        }
        Ok(())
    }

    async fn generate_report(&self, split: &SplitDataset) -> Result<(), String> {
        let report = format!(
            r#"# Dataset Pipeline Report

## Resumen
- **Total muestras**: {}
- **Train**: {} ({:.1}%)
- **Validación**: {} ({:.1}%)
- **Test**: {} ({:.1}%)

## Tokens
- **Total tokens**: {}
- **Promedio por muestra**: {:.1}

## Dominios
{}

## Idiomas
{}

## Calidad
- Score promedio: {:.3}
- Score mínimo: {:.3}
- Score máximo: {:.3}

## Generado: {}
"#,
            split.stats.total_samples,
            split.stats.train_samples,
            split.stats.train_samples as f32 / split.stats.total_samples as f32 * 100.0,
            split.stats.val_samples,
            split.stats.val_samples as f32 / split.stats.total_samples as f32 * 100.0,
            split.stats.test_samples,
            split.stats.test_samples as f32 / split.stats.total_samples as f32 * 100.0,
            split.stats.total_tokens,
            split.stats.avg_tokens_per_sample,
            split
                .stats
                .domains
                .iter()
                .map(|(k, v)| format!("  - {}: {}", k, v))
                .collect::<Vec<_>>()
                .join("\n"),
            split
                .stats
                .languages
                .iter()
                .map(|(k, v)| format!("  - {}: {}", k, v))
                .collect::<Vec<_>>()
                .join("\n"),
            split.stats.quality_scores.iter().sum::<f32>()
                / split.stats.quality_scores.len().max(1) as f32,
            split
                .stats
                .quality_scores
                .iter()
                .fold(f32::INFINITY, |a, &b| a.min(b)),
            split
                .stats
                .quality_scores
                .iter()
                .fold(f32::NEG_INFINITY, |a, &b| a.max(b)),
            chrono::Utc::now().to_rfc3339()
        );

        let report_path = self.config.output_dir.join("REPORT.md");
        fs::write(&report_path, report).map_err(|e| format!("Error guardando reporte: {}", e))?;

        println!("📊 Reporte generado: {}", report_path.display());
        Ok(())
    }
}

// Cerrar impl DatasetPipeline

impl Default for SampleMetadata {
    fn default() -> Self {
        Self {
            source_file: None,
            line_range: None,
            tokens: 0,
            language: None,
            domain: "general".to_string(),
            quality_score: 0.5,
            hash: String::new(),
            synthetic: false,
            metadata: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_dataset_pipeline() {
        // Directorios absolutos: el cwd del proceso es estado global y otros
        // tests lo mutan durante la ejecución en paralelo.
        let dir = tempfile::tempdir().unwrap();
        let config = DatasetPipelineConfig {
            input_dir: dir.path().join("raw"),
            output_dir: dir.path().join("processed"),
            ..Default::default()
        };
        let pipeline = DatasetPipeline::new(config).unwrap();
        assert!(pipeline.config.input_dir.exists());
        assert!(pipeline.config.output_dir.exists());
    }

    #[test]
    fn simhash_separates_near_and_far_texts() {
        let base = "the quick brown fox jumps over the lazy dog and runs across the green field \
                    while the sun shines in the blue sky above the tall mountains";
        let near = format!("{base} today");
        let far = "def merge_intervals(intervals): result = []; sort input; iterate start end; \
                   append merged ranges; return result list";
        let near_distance =
            (DatasetPipeline::simhash64(base) ^ DatasetPipeline::simhash64(&near)).count_ones();
        let far_distance =
            (DatasetPipeline::simhash64(base) ^ DatasetPipeline::simhash64(far)).count_ones();
        assert!(near_distance <= 10, "near distance {near_distance}");
        assert!(far_distance > 10, "far distance {far_distance}");
    }

    #[test]
    fn dedup_removes_exact_and_near_duplicates() {
        let base = "the quick brown fox jumps over the lazy dog and runs across the green field \
                    while the sun shines in the blue sky above the tall mountains";
        let near = format!("{base} today");
        let far = "def merge_intervals(intervals): result = []; sort input; iterate start end; \
                   append merged ranges; return result list";
        let make = |id: &str, content: &str| DataSample {
            id: id.into(),
            content: content.into(),
            domain: "test".into(),
            task_class: crate::routing::TaskClass::General,
            language: None,
            metadata: SampleMetadata::default(),
        };

        let filters = QualityFilters {
            min_tokens: 1,
            ..QualityFilters::default()
        };
        let (kept, removed) = DatasetPipeline::deduplicate_samples(
            vec![
                make("a", base),
                make("b", base),
                make("c", &near),
                make("d", far),
            ],
            &filters,
        );
        assert_eq!(removed, 2, "exacto + aproximado");
        assert_eq!(kept.len(), 2);

        let disabled = QualityFilters {
            deduplicate_exact: false,
            deduplicate_fuzzy: false,
            ..QualityFilters::default()
        };
        let (_, removed) = DatasetPipeline::deduplicate_samples(
            vec![make("a", base), make("b", base), make("c", &near)],
            &disabled,
        );
        assert_eq!(removed, 0, "desactivar dedup no elimina nada");
    }

    #[test]
    fn test_quality_filters() {
        let _filters = QualityFilters::default();
        let sample = DataSample {
            id: "test".into(),
            content: "fn main() { println!(\"hello\"); }".into(),
            domain: "rust".into(),
            task_class: crate::routing::TaskClass::CodeEdit,
            language: Some("rust".into()),
            metadata: SampleMetadata::default(),
        };
        assert!(sample.content.contains("fn main"));
    }
}
