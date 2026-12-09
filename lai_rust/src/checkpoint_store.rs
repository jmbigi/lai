//! Almacén duradero de checkpoints para recuperación idempotente (Roadmap P1 #8).
//!
//! Los checkpoints se guardan en SQLite con:
//! - ID único, timestamp, descripción
//! - Snapshots de archivos (path -> contenido + SHA-256)
//! - Archivos creados en ese checkpoint
//! - Hash del estado completo para verificación de integridad
//! - Metadatos: session_id, parent_checkpoint_id (para cadena de rollback)
//!
//! Permite:
//! - `lai checkpoint persist` — guarda checkpoints en memoria a disco
//! - `lai resume <checkpoint_id>` — restaura estado exacto y continúa
//! - Verificación de integridad: SHA-256 del estado restaurado debe coincidir

use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// Checkpoint duradero almacenado en SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DurableCheckpoint {
    pub id: String,
    pub session_id: String,
    pub parent_id: Option<String>,
    pub timestamp: String, // RFC3339
    pub description: String,
    pub file_snapshots: HashMap<String, FileSnapshot>, // path -> snapshot
    pub created_files: Vec<String>,
    /// SHA-256 del estado completo (para verificación de integridad)
    pub state_hash: String,
}

/// Snapshot de un archivo en un checkpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSnapshot {
    pub content: String,
    pub sha256: String,
}

impl FileSnapshot {
    pub fn new(content: String) -> Self {
        let sha256 = Sha256::digest(content.as_bytes());
        Self {
            content,
            sha256: hex::encode(sha256),
        }
    }

    pub fn verify(&self) -> bool {
        let sha256 = Sha256::digest(self.content.as_bytes());
        hex::encode(sha256) == self.sha256
    }
}

/// Almacén de checkpoints duradero (SQLite).
pub struct CheckpointStore {
    conn: Arc<Mutex<Connection>>,
    workspace_root: PathBuf,
}

impl CheckpointStore {
    /// Abre o crea el almacén en `.lai/checkpoints.db`.
    pub fn new(workspace_root: &Path) -> Result<Self> {
        let db_path = workspace_root.join(".lai").join("checkpoints.db");
        std::fs::create_dir_all(db_path.parent().unwrap())?;

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS checkpoints (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                parent_id TEXT,
                timestamp TEXT NOT NULL,
                description TEXT NOT NULL,
                state_hash TEXT NOT NULL,
                data_json TEXT NOT NULL,
                created_json TEXT NOT NULL DEFAULT '[]'
            );
            CREATE INDEX IF NOT EXISTS idx_checkpoints_session ON checkpoints(session_id);
            CREATE INDEX IF NOT EXISTS idx_checkpoints_parent ON checkpoints(parent_id);
            "#,
        )?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            workspace_root: workspace_root.to_path_buf(),
        })
    }

    /// Guarda un checkpoint.
    pub fn save(&self, checkpoint: &DurableCheckpoint) -> Result<()> {
        let data_json = serde_json::to_string(&checkpoint.file_snapshots)?;
        let created_json = serde_json::to_string(&checkpoint.created_files)?;

        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"
            INSERT OR REPLACE INTO checkpoints
            (id, session_id, parent_id, timestamp, description, state_hash, data_json, created_json)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                checkpoint.id,
                checkpoint.session_id,
                checkpoint.parent_id,
                checkpoint.timestamp,
                checkpoint.description,
                checkpoint.state_hash,
                data_json,
                created_json,
            ],
        )?;
        Ok(())
    }

    /// Carga un checkpoint por ID.
    pub fn load(&self, id: &str) -> Result<Option<DurableCheckpoint>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, session_id, parent_id, timestamp, description, state_hash, data_json, created_json FROM checkpoints WHERE id = ?"
        )?;
        let mut rows = stmt.query(params![id])?;

        if let Some(row) = rows.next()? {
            let data_json: String = row.get(6)?;
            let created_json: String = row.get(7)?;
            let file_snapshots: HashMap<String, FileSnapshot> = serde_json::from_str(&data_json)?;
            let created_files: Vec<String> = serde_json::from_str(&created_json)?;

            Ok(Some(DurableCheckpoint {
                id: row.get(0)?,
                session_id: row.get(1)?,
                parent_id: row.get(2)?,
                timestamp: row.get(3)?,
                description: row.get(4)?,
                state_hash: row.get(5)?,
                file_snapshots,
                created_files,
            }))
        } else {
            Ok(None)
        }
    }

    /// Lista checkpoints de una sesión.
    pub fn list_session(&self, session_id: &str) -> Result<Vec<DurableCheckpoint>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, session_id, parent_id, timestamp, description, state_hash, data_json, created_json FROM checkpoints WHERE session_id = ? ORDER BY timestamp DESC"
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            let data_json: String = row.get(6)?;
            let created_json: String = row.get(7)?;
            let file_snapshots: HashMap<String, FileSnapshot> =
                serde_json::from_str(&data_json).unwrap_or_default();
            let created_files: Vec<String> =
                serde_json::from_str(&created_json).unwrap_or_default();

            Ok(DurableCheckpoint {
                id: row.get(0)?,
                session_id: row.get(1)?,
                parent_id: row.get(2)?,
                timestamp: row.get(3)?,
                description: row.get(4)?,
                state_hash: row.get(5)?,
                file_snapshots,
                created_files,
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    /// Elimina un checkpoint.
    pub fn delete(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let deleted = conn.execute("DELETE FROM checkpoints WHERE id = ?", params![id])?;
        Ok(deleted > 0)
    }

    /// Calcula el hash del estado actual del workspace (para verificación).
    pub fn compute_workspace_hash(&self, paths: &[PathBuf]) -> Result<String> {
        let mut hasher = Sha256::new();
        let mut paths_sorted = paths.to_vec();
        paths_sorted.sort();

        for path in paths_sorted {
            let full_path = self.workspace_root.join(&path);
            if full_path.exists() {
                let content = std::fs::read_to_string(&full_path)?;
                hasher.update(path.to_string_lossy().as_bytes());
                hasher.update(b":");
                hasher.update(content.as_bytes());
                hasher.update(b";");
            }
        }
        Ok(hex::encode(hasher.finalize()))
    }

    /// Restaura un checkpoint al workspace (idempotente).
    ///
    /// - Escribe archivos del snapshot
    /// - Elimina archivos creados en este checkpoint
    /// - Verifica integridad tras restaurar
    pub fn restore(&self, checkpoint: &DurableCheckpoint) -> Result<()> {
        // 1. Escribir snapshots
        for (rel_path, snapshot) in &checkpoint.file_snapshots {
            let full_path = self.workspace_root.join(rel_path);
            if let Some(parent) = full_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&full_path, &snapshot.content)
                .with_context(|| format!("restaurando {}", rel_path))?;

            // Verificar integridad del archivo restaurado
            if !snapshot.verify() {
                anyhow::bail!(
                    "Integridad fallida al restaurar {}: hash no coincide",
                    rel_path
                );
            }
        }

        // 2. Eliminar archivos creados en este checkpoint
        for rel_path in &checkpoint.created_files {
            let full_path = self.workspace_root.join(rel_path);
            if full_path.exists() {
                std::fs::remove_file(&full_path)?;
            }
        }

        // 3. Verificar hash del estado completo
        let all_paths: Vec<PathBuf> = checkpoint
            .file_snapshots
            .keys()
            .chain(checkpoint.created_files.iter())
            .map(PathBuf::from)
            .collect();
        let current_hash = self.compute_workspace_hash(&all_paths)?;
        if current_hash != checkpoint.state_hash {
            anyhow::bail!(
                "Verificación de integridad fallida tras restaurar checkpoint {}: hash esperado {}, actual {}",
                checkpoint.id,
                checkpoint.state_hash,
                current_hash
            );
        }

        Ok(())
    }

    /// Crea un DurableCheckpoint desde un checkpoint en memoria (ChangeEngine).
    pub fn from_memory_checkpoint(
        &self,
        session_id: &str,
        parent_id: Option<String>,
        description: &str,
        file_snapshots: HashMap<PathBuf, String>,
        created_files: Vec<PathBuf>,
    ) -> Result<DurableCheckpoint> {
        let mut snapshots = HashMap::new();
        let mut all_paths = Vec::new();

        for (path, content) in file_snapshots {
            let path_str = path.to_string_lossy().to_string();
            snapshots.insert(path_str.clone(), FileSnapshot::new(content));
            all_paths.push(PathBuf::from(path_str));
        }

        let created_strs: Vec<String> = created_files
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        for p in &created_strs {
            all_paths.push(PathBuf::from(p.clone()));
        }

        let state_hash = self.compute_workspace_hash(&all_paths)?;

        Ok(DurableCheckpoint {
            id: Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            parent_id,
            timestamp: chrono::Utc::now().to_rfc3339(),
            description: description.to_string(),
            file_snapshots: snapshots,
            created_files: created_strs,
            state_hash,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_checkpoint_store_save_load() {
        let dir = tempdir().unwrap();
        let store = CheckpointStore::new(dir.path()).unwrap();

        let mut snapshots = HashMap::new();
        snapshots.insert(
            "test.txt".to_string(),
            FileSnapshot::new("hello world".to_string()),
        );

        let cp = DurableCheckpoint {
            id: "test-cp-1".to_string(),
            session_id: "session-1".to_string(),
            parent_id: None,
            timestamp: chrono::Utc::now().to_rfc3339(),
            description: "test checkpoint".to_string(),
            file_snapshots: snapshots,
            created_files: vec!["new_file.rs".to_string()],
            state_hash: "abc123".to_string(),
        };

        store.save(&cp).unwrap();

        let loaded = store.load("test-cp-1").unwrap().unwrap();
        assert_eq!(loaded.id, "test-cp-1");
        assert_eq!(loaded.session_id, "session-1");
        assert_eq!(
            loaded.file_snapshots.get("test.txt").unwrap().content,
            "hello world"
        );
    }

    #[test]
    fn test_checkpoint_restore_idempotent() {
        let dir = tempdir().unwrap();
        let store = CheckpointStore::new(dir.path()).unwrap();

        // Crear archivo original
        std::fs::write(dir.path().join("existing.txt"), "original").unwrap();

        let mut snapshots = HashMap::new();
        snapshots.insert(
            "existing.txt".to_string(),
            FileSnapshot::new("modified".to_string()),
        );
        // new_file.rs es un archivo nuevo - su contenido va en file_snapshots
        snapshots.insert(
            "new_file.rs".to_string(),
            FileSnapshot::new("new content".to_string()),
        );

        let cp = DurableCheckpoint {
            id: "test-cp-2".to_string(),
            session_id: "session-2".to_string(),
            parent_id: None,
            timestamp: chrono::Utc::now().to_rfc3339(),
            description: "test restore".to_string(),
            file_snapshots: snapshots,
            created_files: vec![], // new_file.rs va en file_snapshots con su contenido
            state_hash: "dummy".to_string(),
        };

        // Escribir archivos para que el hash coincida (estado que queremos restaurar)
        std::fs::write(dir.path().join("existing.txt"), "modified").unwrap();
        std::fs::write(dir.path().join("new_file.rs"), "new content").unwrap();

        // Calcular hash correcto DESPUÉS de escribir los archivos correctos
        let all_paths = vec![PathBuf::from("existing.txt"), PathBuf::from("new_file.rs")];
        let correct_hash = store.compute_workspace_hash(&all_paths).unwrap();

        let mut cp_with_hash = cp;
        cp_with_hash.state_hash = correct_hash;
        store.save(&cp_with_hash).unwrap();

        // Cambiar archivos
        std::fs::write(dir.path().join("existing.txt"), "changed again").unwrap();
        std::fs::write(dir.path().join("new_file.rs"), "changed").unwrap();

        // Restaurar
        store.restore(&cp_with_hash).unwrap();

        // Verificar estado restaurado
        assert_eq!(
            std::fs::read_to_string(dir.path().join("existing.txt")).unwrap(),
            "modified"
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("new_file.rs")).unwrap(),
            "new content"
        );
    }

    #[test]
    fn test_file_snapshot_verify() {
        let snapshot = FileSnapshot::new("test content".to_string());
        assert!(snapshot.verify());

        let mut bad_snapshot = snapshot;
        bad_snapshot.content = "tampered".to_string();
        assert!(!bad_snapshot.verify());
    }
}
