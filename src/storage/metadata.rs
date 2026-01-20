//!  Metadata storage for filesystem inodes and files.

use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::error::Result;
use crate::utils;

/// Inode metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InodeMetadata {
    /// Inode number
    pub ino: u64,

    /// File size in bytes
    pub size: u64,

    /// Number of hard links
    pub nlink: u32,

    /// File mode/permissions
    pub mode: u32,

    /// User ID
    pub uid: u32,

    /// Group ID
    pub gid: u32,

    /// Access time
    pub atime: u64,

    /// Modification time
    pub mtime: u64,

    /// Change time
    pub ctime: u64,

    /// Creation time
    pub crtime: u64,

    /// Chunk hashes (for files)
    pub chunks: Vec<[u8; 32]>,

    /// Children (for directories)
    pub children: Vec<String>,
}

/// File metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadata {
    /// Inode number
    pub ino: u64,

    /// Parent inode
    pub parent: u64,

    /// Filename
    pub name: String,

    /// File type and metadata
    pub metadata: InodeMetadata,
}

/// Metadata store
pub struct MetadataStore {
    /// Inode map
    inodes: DashMap<u64, InodeMetadata>,

    /// Path to inode map
    paths: DashMap<PathBuf, u64>,

    /// Storage path
    path: PathBuf,

    /// Next inode number
    next_ino: std::sync::atomic::AtomicU64,
}

impl MetadataStore {
    /// Create a new metadata store
    pub fn new(path: PathBuf) -> Result<Self> {
        fs::create_dir_all(&path)?;

        Ok(Self {
            inodes:  DashMap::new(),
            paths: DashMap::new(),
            path,
            next_ino: std::sync::atomic::AtomicU64::new(2), // 1 is root
        })
    }

    /// Allocate a new inode number
    pub fn alloc_ino(&self) -> u64 {
        self.next_ino
            .fetch_add(1, std::sync::atomic::Ordering:: SeqCst)
    }

    /// Get inode metadata
    pub fn get(&self, ino: u64) -> Option<InodeMetadata> {
        self.inodes.get(&ino).map(|e| e.clone())
    }

    /// Put inode metadata
    pub fn put(&self, ino: u64, metadata: InodeMetadata) {
        self.inodes.insert(ino, metadata);
    }

    /// Remove inode
    pub fn remove(&self, ino: u64) -> Option<InodeMetadata> {
        self.inodes.remove(&ino).map(|(_, v)| v)
    }

    /// Flush metadata to disk (no-op for now, could implement persistence)
    pub fn flush(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_metadata_store() {
        let temp_dir = TempDir:: new().unwrap();
        let store = MetadataStore::new(temp_dir.path().to_path_buf()).unwrap();

        let ino = store.alloc_ino();
        let metadata = InodeMetadata {
            ino,
            size: 1000,
            nlink: 1,
            mode: 0o644,
            uid: 1000,
            gid: 1000,
            atime: utils::current_timestamp(),
            mtime: utils::current_timestamp(),
            ctime: utils::current_timestamp(),
            crtime: utils::current_timestamp(),
            chunks: vec![],
            children: vec![],
        };

        store. put(ino, metadata.clone());
        let retrieved = store.get(ino).unwrap();
        assert_eq!(retrieved.size, 1000);

        store.remove(ino);
        assert!(store.get(ino).is_none());
    }
}