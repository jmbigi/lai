//! ChangeEngine - Motor de cambios controlados con diff/patch y checkpoints.
//! Implementa aplicación segura de cambios con rollback automático.
//! REQ-039: Gestión de checkpoints y rollback
//! Roadmap P1 #8: Checkpoints idempotentes y recuperación verificada (resume end-to-end)

use crate::checkpoint_store::{CheckpointStore, DurableCheckpoint};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

/// Execution state for the FSM
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ExecutionState {
    Idle,
    Planning,
    Authorizing,
    Executing,
    Verifying,
    Diagnosing,
    Repairing,
    Checkpointing,
    RollingBack,
    Completed,
    Failed,
    Blocked,
    Aborted,
}

/// Execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    pub success: bool,
    pub final_state: ExecutionState,
    pub completed_steps: Vec<String>,
    pub failed_step: Option<String>,
    pub error: Option<String>,
    pub duration: Duration,
}

/// Tipo de operación de cambio
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeType {
    Create,
    Update,
    Delete,
    Move,
}

/// Representa un cambio individual en un archivo
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChange {
    pub change_type: ChangeType,
    pub file_path: PathBuf,
    pub old_content: Option<String>,
    pub new_content: Option<String>,
    pub diff: Option<String>,
}

/// Conjunto de cambios para una operación
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeSet {
    pub id: String,
    pub description: String,
    pub changes: Vec<FileChange>,
    pub created_at: String,
    pub author: String,
}

/// Checkpoint para rollback
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub id: String,
    pub changeset_id: String,
    pub timestamp: String,
    pub file_snapshots: HashMap<PathBuf, String>,
    /// Files created by the changeset. They are removed on rollback.
    #[serde(default)]
    pub created_files: Vec<PathBuf>,
    pub metadata: HashMap<String, String>,
}

/// Motor de cambios con soporte para checkpoints y rollback
pub struct ChangeEngine {
    workspace_root: PathBuf,
    checkpoints: Arc<RwLock<HashMap<String, Checkpoint>>>,
    pending_changes: Arc<RwLock<Vec<FileChange>>>,
    config: ChangeEngineConfig,
    /// Almacén duradero de checkpoints (Roadmap P1 #8)
    durable_store: Option<CheckpointStore>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeEngineConfig {
    pub max_checkpoints: usize,
    pub auto_checkpoint: bool,
    pub checkpoint_dir: PathBuf,
    pub max_diff_size: usize,
    pub require_confirmation: bool,
}

impl Default for ChangeEngineConfig {
    fn default() -> Self {
        Self {
            max_checkpoints: 50,
            auto_checkpoint: true,
            checkpoint_dir: PathBuf::from(".lai/checkpoints"),
            max_diff_size: 100_000,
            require_confirmation: false,
        }
    }
}

impl ChangeEngine {
    pub fn new(workspace_root: PathBuf, mut config: ChangeEngineConfig) -> Result<Self> {
        // Keep checkpoints inside the workspace when a relative path is used.
        if config.checkpoint_dir.is_relative() {
            config.checkpoint_dir = workspace_root.join(&config.checkpoint_dir);
        }
        fs::create_dir_all(&config.checkpoint_dir).with_context(|| {
            format!(
                "creating checkpoint dir {}",
                config.checkpoint_dir.display()
            )
        })?;

        // Inicializar almacén duradero de checkpoints (Roadmap P1 #8)
        let durable_store = CheckpointStore::new(&workspace_root).ok();

        Ok(Self {
            workspace_root,
            checkpoints: Arc::new(RwLock::new(HashMap::new())),
            pending_changes: Arc::new(RwLock::new(Vec::new())),
            config,
            durable_store,
        })
    }

    /// Añadir un cambio pendiente
    pub fn add_change(&self, change: FileChange) -> Result<()> {
        if let Some(diff) = &change.diff {
            if diff.len() > self.config.max_diff_size {
                return Err(anyhow::anyhow!(
                    "Diff too large: {} bytes (max: {})",
                    diff.len(),
                    self.config.max_diff_size
                ));
            }
        }
        self.pending_changes.write().unwrap().push(change);
        Ok(())
    }

    /// Aplicar todos los cambios pendientes
    pub fn apply_changes(&self, description: &str) -> Result<ChangeSet> {
        // Take the pending changes out before creating the checkpoint: holding
        // this write lock while create_checkpoint() reads it would deadlock.
        let changes: Vec<FileChange> = {
            let mut pending = self.pending_changes.write().unwrap();
            if pending.is_empty() {
                return Err(anyhow::anyhow!("No pending changes to apply"));
            }
            std::mem::take(&mut *pending)
        };

        let changeset_id = uuid::Uuid::new_v4().to_string();

        // Crear checkpoint antes de aplicar si está habilitado
        let checkpoint_id = if self.config.auto_checkpoint {
            match self.create_checkpoint_for(&changes, &changeset_id, "Pre-apply checkpoint") {
                Ok(id) => Some(id),
                Err(e) => {
                    self.pending_changes.write().unwrap().extend(changes);
                    return Err(e);
                }
            }
        } else {
            None
        };

        let mut applied_changes = Vec::with_capacity(changes.len());

        for change in &changes {
            if let Err(e) = self.apply_single_change(change) {
                // Restore the pre-apply state before returning the error.
                if let Some(id) = &checkpoint_id {
                    let _ = self.rollback(id);
                }
                self.pending_changes.write().unwrap().extend(changes);
                return Err(e);
            }
            applied_changes.push(change.clone());
        }

        let changeset = ChangeSet {
            id: uuid::Uuid::new_v4().to_string(),
            description: description.to_string(),
            changes: applied_changes,
            created_at: chrono::Utc::now().to_rfc3339(),
            author: "lai".to_string(),
        };

        Ok(changeset)
    }

    /// Aplicar un cambio individual
    fn apply_single_change(&self, change: &FileChange) -> Result<()> {
        let full_path = self.workspace_root.join(&change.file_path);

        match change.change_type {
            ChangeType::Create => {
                if full_path.exists() {
                    return Err(anyhow::anyhow!(
                        "File already exists: {}",
                        change.file_path.display()
                    ));
                }
                if let Some(parent) = full_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                if let Some(content) = &change.new_content {
                    fs::write(&full_path, content)?;
                }
            }
            ChangeType::Update => {
                if !full_path.exists() {
                    return Err(anyhow::anyhow!(
                        "File does not exist: {}",
                        change.file_path.display()
                    ));
                }
                if let Some(content) = &change.new_content {
                    fs::write(&full_path, content)?;
                }
            }
            ChangeType::Delete => {
                if full_path.exists() {
                    fs::remove_file(&full_path)?;
                }
            }
            ChangeType::Move => {
                if let (Some(_old), Some(new)) = (&change.old_content, &change.new_content) {
                    let new_path = self.workspace_root.join(new);
                    if let Some(parent) = new_path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::rename(&full_path, &new_path)?;
                }
            }
        }
        Ok(())
    }

    /// Crear checkpoint para rollback (estado ANTES de aplicar cambios pendientes)
    pub fn create_checkpoint(&self, changeset_id: &str, description: &str) -> Result<String> {
        let pending = self.pending_changes.read().unwrap().clone();
        self.create_checkpoint_for(&pending, changeset_id, description)
    }

    /// Crear checkpoint desde estado ACTUAL en disco (post-apply).
    /// Útil para checkpoints atómicos tras cada tool call exitoso.
    pub fn create_checkpoint_from_disk(
        &self,
        file_paths: &[PathBuf],
        description: &str,
    ) -> Result<String> {
        let checkpoint_id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();

        let mut snapshots = HashMap::new();
        let mut created_files = Vec::new();

        for path in file_paths {
            let full_path = self.workspace_root.join(path);
            if full_path.exists() {
                let content = fs::read_to_string(&full_path)
                    .with_context(|| format!("snapshotting {}", full_path.display()))?;
                snapshots.insert(path.clone(), content);
            } else {
                created_files.push(path.clone());
            }
        }

        let checkpoint = Checkpoint {
            id: checkpoint_id.clone(),
            changeset_id: "post-apply".to_string(),
            timestamp: now,
            file_snapshots: snapshots,
            created_files,
            metadata: {
                let mut m = HashMap::new();
                m.insert("description".to_string(), description.to_string());
                m
            },
        };

        self.checkpoints
            .write()
            .unwrap()
            .insert(checkpoint_id.clone(), checkpoint);

        self.cleanup_old_checkpoints()?;
        Ok(checkpoint_id)
    }

    /// Crear checkpoint para un conjunto concreto de cambios.
    ///
    /// No adquiere el lock de `pending_changes`, por lo que es seguro llamarlo
    /// mientras el llamador ya tiene esos cambios en su poder.
    fn create_checkpoint_for(
        &self,
        changes: &[FileChange],
        changeset_id: &str,
        description: &str,
    ) -> Result<String> {
        let checkpoint_id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();

        let mut snapshots = HashMap::new();
        let mut created_files = Vec::new();

        for change in changes {
            let full_path = self.workspace_root.join(&change.file_path);
            if full_path.exists() {
                let content = fs::read_to_string(&full_path)
                    .with_context(|| format!("snapshotting {}", full_path.display()))?;
                snapshots.insert(change.file_path.clone(), content);
            } else {
                match change.change_type {
                    ChangeType::Create => created_files.push(change.file_path.clone()),
                    ChangeType::Move => {
                        if let Some(new_path) = &change.new_content {
                            created_files.push(PathBuf::from(new_path));
                        }
                    }
                    _ => {}
                }
            }
        }

        let checkpoint = Checkpoint {
            id: checkpoint_id.clone(),
            changeset_id: changeset_id.to_string(),
            timestamp: now,
            file_snapshots: snapshots.clone(),
            created_files: created_files.clone(),
            metadata: {
                let mut m = HashMap::new();
                m.insert("description".to_string(), description.to_string());
                m
            },
        };

        self.checkpoints
            .write()
            .unwrap()
            .insert(checkpoint_id.clone(), checkpoint.clone());

        // Persistir en almacén duradero (Roadmap P1 #8)
        if let Some(store) = &self.durable_store {
            let durable_cp = store.from_memory_checkpoint(
                "default", // session_id - se podría mejorar con session_id real
                None,      // parent_id
                description,
                snapshots,
                created_files,
            )?;
            store.save(&durable_cp)?;
        }

        // Limpiar checkpoints antiguos si excede el máximo
        self.cleanup_old_checkpoints()?;

        Ok(checkpoint_id)
    }

    /// Rollback a un checkpoint específico
    pub fn rollback(&self, checkpoint_id: &str) -> Result<()> {
        let checkpoint = self
            .checkpoints
            .read()
            .unwrap()
            .get(checkpoint_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Checkpoint not found: {}", checkpoint_id))?;

        // Get the set of files that existed at the checkpoint
        let checkpoint_files: std::collections::HashSet<PathBuf> =
            checkpoint.file_snapshots.keys().cloned().collect();

        // Get current files in workspace
        let mut current_files = Vec::new();
        for entry in walkdir::WalkDir::new(&self.workspace_root)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry
                .path()
                .strip_prefix(&self.workspace_root)
                .unwrap()
                .to_path_buf();
            if !path.as_os_str().is_empty() {
                current_files.push(path);
            }
        }

        // Remove files that exist now but didn't exist at the checkpoint.
        // Metadata directories are never part of the user changeset: deleting
        // them fails on Windows while their handles are open (SQLite) and would
        // destroy the durable checkpoint store.
        let checkpoint_rel = self
            .config
            .checkpoint_dir
            .strip_prefix(&self.workspace_root)
            .ok()
            .map(|p| p.to_path_buf());
        for path in current_files {
            if path.starts_with(".lai")
                || path.starts_with(".git")
                || checkpoint_rel
                    .as_ref()
                    .map(|cp| path.starts_with(cp))
                    .unwrap_or(false)
            {
                continue;
            }
            if !checkpoint_files.contains(&path) {
                let full_path = self.workspace_root.join(&path);
                if full_path.is_dir() {
                    fs::remove_dir_all(&full_path)?;
                } else if full_path.exists() {
                    fs::remove_file(&full_path)?;
                }
            }
        }

        // Restore files from checkpoint snapshots
        for (path, content) in &checkpoint.file_snapshots {
            let full_path = self.workspace_root.join(path);
            if let Some(parent) = full_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&full_path, content)?;
        }

        // Eliminar checkpoint después de rollback
        self.checkpoints.write().unwrap().remove(checkpoint_id);

        Ok(())
    }

    /// Rollback **acotado** a los paths de un checkpoint.
    ///
    /// A diferencia de [`rollback`], no recorre ni borra el resto del
    /// workspace. Es el método seguro para checkpoints creados con
    /// `create_checkpoint_from_disk(&[paths], ...)` antes de un paso.
    pub fn rollback_paths(&self, checkpoint_id: &str) -> Result<()> {
        let checkpoint = self
            .checkpoints
            .read()
            .unwrap()
            .get(checkpoint_id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Checkpoint not found: {}", checkpoint_id))?;

        for path in &checkpoint.created_files {
            let full_path = self.workspace_root.join(path);
            if full_path.is_dir() {
                fs::remove_dir_all(&full_path)?;
            } else if full_path.exists() {
                fs::remove_file(&full_path)?;
            }
        }

        for (path, content) in &checkpoint.file_snapshots {
            let full_path = self.workspace_root.join(path);
            if let Some(parent) = full_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&full_path, content)?;
        }

        self.checkpoints.write().unwrap().remove(checkpoint_id);
        Ok(())
    }

    /// Listar checkpoints disponibles
    pub fn list_checkpoints(&self) -> Vec<Checkpoint> {
        self.checkpoints.read().unwrap().values().cloned().collect()
    }

    /// Lista checkpoints duraderos de una sesión (Roadmap P1 #8).
    pub fn list_durable_checkpoints(&self, session_id: &str) -> Result<Vec<DurableCheckpoint>> {
        if let Some(store) = &self.durable_store {
            store.list_session(session_id)
        } else {
            Ok(Vec::new())
        }
    }

    /// Restaura un checkpoint duradero al workspace (Roadmap P1 #8).
    ///
    /// - Verifica integridad con SHA-256
    /// - Es idempotente: se puede llamar múltiples veces
    /// - Actualiza los checkpoints en memoria
    pub fn restore_durable_checkpoint(&self, checkpoint_id: &str) -> Result<()> {
        let store = self
            .durable_store
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Almacén duradero no disponible"))?;

        let durable_cp = store.load(checkpoint_id)?.ok_or_else(|| {
            anyhow::anyhow!("Checkpoint duradero no encontrado: {}", checkpoint_id)
        })?;

        // Restaurar archivos
        store.restore(&durable_cp)?;

        // Actualizar checkpoints en memoria
        let mut mem_checkpoints = self.checkpoints.write().unwrap();
        let mem_cp = Checkpoint {
            id: durable_cp.id.clone(),
            changeset_id: "restored".to_string(),
            timestamp: durable_cp.timestamp,
            file_snapshots: durable_cp
                .file_snapshots
                .iter()
                .map(|(k, v)| (PathBuf::from(k), v.content.clone()))
                .collect(),
            created_files: durable_cp.created_files.iter().map(PathBuf::from).collect(),
            metadata: {
                let mut m = HashMap::new();
                m.insert("description".to_string(), durable_cp.description);
                m.insert("restored_from".to_string(), checkpoint_id.to_string());
                m
            },
        };
        mem_checkpoints.insert(durable_cp.id, mem_cp);

        Ok(())
    }

    /// Elimina un checkpoint duradero.
    pub fn delete_durable_checkpoint(&self, checkpoint_id: &str) -> Result<bool> {
        if let Some(store) = &self.durable_store {
            store.delete(checkpoint_id)
        } else {
            Ok(false)
        }
    }

    /// Limpiar checkpoints antiguos
    fn cleanup_old_checkpoints(&self) -> Result<()> {
        let mut checkpoints = self.checkpoints.write().unwrap();
        if checkpoints.len() > self.config.max_checkpoints {
            let mut sorted: Vec<_> = checkpoints
                .iter()
                .map(|(k, v)| (k.clone(), v.timestamp.clone()))
                .collect();
            sorted.sort_by(|a, b| a.1.cmp(&b.1));

            let to_remove = sorted.len() - self.config.max_checkpoints;
            for (id, _) in sorted.iter().take(to_remove) {
                checkpoints.remove(id);
            }
        }
        Ok(())
    }

    /// Obtener cambios pendientes
    pub fn get_pending_changes(&self) -> Vec<FileChange> {
        self.pending_changes.read().unwrap().clone()
    }

    /// Limpiar cambios pendientes
    pub fn clear_pending_changes(&self) {
        self.pending_changes.write().unwrap().clear();
    }
}

/// Generar diff entre dos contenidos
pub fn generate_diff(old: &str, new: &str, file_path: &Path) -> String {
    use difference::{Changeset, Difference};

    let changeset = Changeset::new(old, new, "\n");
    let mut output = String::new();

    output.push_str(&format!("--- a/{}\n", file_path.display()));
    output.push_str(&format!("+++ b/{}\n", file_path.display()));

    for diff in changeset.diffs {
        match diff {
            Difference::Same(text) => {
                for line in text.lines() {
                    output.push_str(&format!(" {}\n", line));
                }
            }
            Difference::Add(text) => {
                for line in text.lines() {
                    output.push_str(&format!("+{}\n", line));
                }
            }
            Difference::Rem(text) => {
                for line in text.lines() {
                    output.push_str(&format!("-{}\n", line));
                }
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_change_engine_basic() {
        let temp_dir = TempDir::new().unwrap();
        let config = ChangeEngineConfig::default();
        let engine = ChangeEngine::new(temp_dir.path().to_path_buf(), config).unwrap();

        // Test create
        engine
            .add_change(FileChange {
                change_type: ChangeType::Create,
                file_path: PathBuf::from("test.txt"),
                old_content: None,
                new_content: Some("Hello World".to_string()),
                diff: None,
            })
            .unwrap();

        let changeset = engine.apply_changes("Create test file").unwrap();
        assert_eq!(changeset.changes.len(), 1);
        assert!(temp_dir.path().join("test.txt").exists());

        // Test rollback
        let checkpoints = engine.list_checkpoints();
        assert!(!checkpoints.is_empty());

        let checkpoint_id = checkpoints[0].id.clone();
        engine.rollback(&checkpoint_id).unwrap();
        assert!(!temp_dir.path().join("test.txt").exists());
    }

    /// Test atómico: checkpoint post-apply y rollback al último preserva estado correcto
    /// (Simula lo que hace subagent_executor: checkpoint tras cada paso exitoso, rollback al último si falla el siguiente)
    #[test]
    fn test_atomic_rollback_multiple_checkpoints() {
        let temp_dir = TempDir::new().unwrap();
        let config = ChangeEngineConfig::default();
        let engine = ChangeEngine::new(temp_dir.path().to_path_buf(), config).unwrap();

        // Paso 1: Crear archivo A
        engine
            .add_change(FileChange {
                change_type: ChangeType::Create,
                file_path: PathBuf::from("file_a.txt"),
                old_content: None,
                new_content: Some("A v1".to_string()),
                diff: None,
            })
            .unwrap();
        engine.apply_changes("Create file A").unwrap();
        assert!(temp_dir.path().join("file_a.txt").exists());

        // Checkpoint post-apply tras paso 1
        let _cp1 = engine
            .create_checkpoint_from_disk(
                &[PathBuf::from("file_a.txt")],
                "After step 1: create file A",
            )
            .unwrap();

        // Paso 2: Modificar A y crear B
        engine
            .add_change(FileChange {
                change_type: ChangeType::Update,
                file_path: PathBuf::from("file_a.txt"),
                old_content: Some("A v1".to_string()),
                new_content: Some("A v2".to_string()),
                diff: None,
            })
            .unwrap();
        engine
            .add_change(FileChange {
                change_type: ChangeType::Create,
                file_path: PathBuf::from("file_b.txt"),
                old_content: None,
                new_content: Some("B v1".to_string()),
                diff: None,
            })
            .unwrap();
        engine.apply_changes("Update A, create B").unwrap();
        assert_eq!(
            std::fs::read_to_string(temp_dir.path().join("file_a.txt")).unwrap(),
            "A v2"
        );
        assert!(temp_dir.path().join("file_b.txt").exists());

        // Checkpoint post-apply tras paso 2 (este es el "último checkpoint exitoso")
        let cp2 = engine
            .create_checkpoint_from_disk(
                &[PathBuf::from("file_a.txt"), PathBuf::from("file_b.txt")],
                "After step 2: update A, create B",
            )
            .unwrap();

        // Paso 3: Modificar B (simula un tool call que luego falla)
        engine
            .add_change(FileChange {
                change_type: ChangeType::Update,
                file_path: PathBuf::from("file_b.txt"),
                old_content: Some("B v1".to_string()),
                new_content: Some("B v2".to_string()),
                diff: None,
            })
            .unwrap();
        engine.apply_changes("Update B").unwrap();
        assert_eq!(
            std::fs::read_to_string(temp_dir.path().join("file_b.txt")).unwrap(),
            "B v2"
        );

        // Simular fallo en paso 4 -> rollback al último checkpoint exitoso (cp2, después de paso 2)
        engine.rollback(&cp2).unwrap();

        // Estado debe ser el del checkpoint cp2: A v2, B v1
        assert_eq!(
            std::fs::read_to_string(temp_dir.path().join("file_a.txt")).unwrap(),
            "A v2"
        );
        assert_eq!(
            std::fs::read_to_string(temp_dir.path().join("file_b.txt")).unwrap(),
            "B v1"
        );
    }

    #[test]
    fn rollback_paths_only_touches_snapshot_paths() {
        let temp_dir = TempDir::new().unwrap();
        let engine =
            ChangeEngine::new(temp_dir.path().to_path_buf(), ChangeEngineConfig::default())
                .unwrap();
        std::fs::write(temp_dir.path().join("restore.txt"), "before").unwrap();
        std::fs::write(temp_dir.path().join("unrelated.txt"), "keep").unwrap();

        let cp = engine
            .create_checkpoint_from_disk(
                &[PathBuf::from("restore.txt"), PathBuf::from("created.txt")],
                "pre-step",
            )
            .unwrap();

        std::fs::write(temp_dir.path().join("restore.txt"), "after").unwrap();
        std::fs::write(temp_dir.path().join("created.txt"), "new").unwrap();
        std::fs::write(temp_dir.path().join("unrelated.txt"), "still keep").unwrap();

        engine.rollback_paths(&cp).unwrap();

        assert_eq!(
            std::fs::read_to_string(temp_dir.path().join("restore.txt")).unwrap(),
            "before"
        );
        assert!(!temp_dir.path().join("created.txt").exists());
        assert_eq!(
            std::fs::read_to_string(temp_dir.path().join("unrelated.txt")).unwrap(),
            "still keep"
        );
        assert!(engine.list_checkpoints().is_empty());
    }
}
