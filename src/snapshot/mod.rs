//! Snapshot management for the deduplicating FUSE filesystem.
//!
//! Implements Copy-on-Write (CoW) snapshots for point-in-time backups. 

pub mod cow;

use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::{DedupError, Result};
use crate::utils;

pub use cow::CowManager;

/// Snapshot metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    /// Snapshot ID
    pub id: u64,

    /// Snapshot name
    pub name: String,

    /// Creation timestamp
    pub created_at: u64,

    /// Root inode of snapshot
    pub root_ino: u64,

    /// Description
    pub description: String,

    /// Read-only flag
    pub read_only: bool,
}

/// Snapshot manager
pub struct SnapshotManager {
    /// Active snapshots
    snapshots: DashMap<u64, Snapshot>,

    /// Copy-on-Write manager
    cow_manager: Arc<CowManager>,

    /// Next snapshot ID
    next_id:  std::sync::atomic::AtomicU64,
}

impl SnapshotManager {
    /// Create a new snapshot manager
    pub fn new() -> Self {
        Self {
            snapshots: DashMap::new(),
            cow_manager: Arc::new(CowManager::new()),
            next_id: std::sync::atomic::AtomicU64::new(1),
        }
    }

    /// Create a snapshot
    pub fn create(&self, name: String, root_ino: u64, description: String) -> Result<u64> {
        let id = self
            .next_id
            . fetch_add(1, std:: sync::atomic::Ordering::SeqCst);

        let snapshot = Snapshot {
            id,
            name:  name.clone(),
            created_at: utils::current_timestamp(),
            root_ino,
            description,
            read_only: true,
        };

        // Check if name already exists
        for entry in self.snapshots.iter() {
            if entry.value().name == name {
                return Err(DedupError:: Snapshot(format!(
                    "Snapshot '{}' already exists",
                    name
                )));
            }
        }

        self.snapshots.insert(id, snapshot);
        Ok(id)
    }

    /// Delete a snapshot
    pub fn delete(&self, id:  u64) -> Result<()> {
        if self.snapshots.remove(&id).is_none() {
            return Err(DedupError::Snapshot(format!(
                "Snapshot {} not found",
                id
            )));
        }
        Ok(())
    }

    /// Get snapshot by ID
    pub fn get(&self, id:  u64) -> Result<Snapshot> {
        self.snapshots
            .get(&id)
            .map(|e| e.value().clone())
            .ok_or_else(|| DedupError::Snapshot(format!("Snapshot {} not found", id)))
    }

    /// Get snapshot by name
    pub fn get_by_name(&self, name:  &str) -> Result<Snapshot> {
        for entry in self.snapshots.iter() {
            if entry.value().name == name {
                return Ok(entry.value().clone());
            }
        }
        Err(DedupError::Snapshot(format!(
            "Snapshot '{}' not found",
            name
        )))
    }

    /// List all snapshots
    pub fn list(&self) -> Vec<Snapshot> {
        self.snapshots
            .iter()
            .map(|e| e.value().clone())
            .collect()
    }

    /// Get CoW manager
    pub fn cow_manager(&self) -> &Arc<CowManager> {
        &self.cow_manager
    }
}

impl Default for SnapshotManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_snapshot() {
        let manager = SnapshotManager::new();

        let id = manager
            .create("test-snapshot". to_string(), 1, "Test". to_string())
            .unwrap();

        let snapshot = manager.get(id).unwrap();
        assert_eq!(snapshot.name, "test-snapshot");
        assert_eq!(snapshot. root_ino, 1);
    }

    #[test]
    fn test_duplicate_name() {
        let manager = SnapshotManager::new();

        manager
            .create("duplicate". to_string(), 1, "Test".to_string())
            .unwrap();

        let result = manager.create("duplicate".to_string(), 1, "Test".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_delete_snapshot() {
        let manager = SnapshotManager:: new();

        let id = manager
            .create("to-delete".to_string(), 1, "Test".to_string())
            .unwrap();

        manager.delete(id).unwrap();
        assert!(manager.get(id).is_err());
    }

    #[test]
    fn test_list_snapshots() {
        let manager = SnapshotManager:: new();

        manager
            .create("snap1".to_string(), 1, "Test".to_string())
            .unwrap();
        manager
            .create("snap2".to_string(), 1, "Test".to_string())
            .unwrap();

        let list = manager.list();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_get_by_name() {
        let manager = SnapshotManager::new();

        manager
            .create("named-snap".to_string(), 1, "Test".to_string())
            .unwrap();

        let snapshot = manager.get_by_name("named-snap").unwrap();
        assert_eq!(snapshot.name, "named-snap");
    }
}