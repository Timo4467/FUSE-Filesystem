//!  FUSE filesystem implementation.
//! 
//! Main filesystem layer that implements FUSE operations.

pub mod fuse_ops;
pub mod inode;

use fuser::MountOption;
use std::path::Path;
use std::sync::Arc;

use crate::config::Config;
use crate::error::Result;
use crate::snapshot::SnapshotManager;
use crate::storage::{InodeMetadata, StorageManager};

pub use fuse_ops::FuseFilesystem;
pub use inode::InodeTable;

/// Main deduplicating filesystem
pub struct DedupFilesystem {
    /// Storage manager
    storage: Arc<StorageManager>,

    /// Inode table
    inodes: Arc<InodeTable>,

    /// Snapshot manager
    snapshots: Arc<SnapshotManager>,

    /// Configuration
    config: Config,
}

impl DedupFilesystem {
    /// Create a new filesystem
    pub fn new(config: Config) -> Result<Self> {
        let storage = Arc::new(StorageManager::new(config.clone())?);
        let inodes = Arc::new(InodeTable::new());
        let snapshots = Arc::new(SnapshotManager::new());

        // Initialize root inode
        let root = InodeMetadata {
            ino: crate::ROOT_INODE,
            size: 0,
            nlink: 2,
            mode: 0o755 | libc::S_IFDIR,
            uid: 0,
            gid: 0,
            atime: crate::utils::current_timestamp(),
            mtime: crate:: utils::current_timestamp(),
            ctime: crate::utils:: current_timestamp(),
            crtime: crate::utils::current_timestamp(),
            chunks: vec![],
            children: vec![],
        };

        storage.metadata().put(crate::ROOT_INODE, root);
        inodes.insert(crate::ROOT_INODE);

        Ok(Self {
            storage,
            inodes,
            snapshots,
            config,
        })
    }

    /// Mount the filesystem
    pub fn mount(&self, mountpoint: &Path) -> Result<()> {
        let mut options = vec![
            MountOption::FSName("dedup-fuse".to_string()),
            MountOption::Subtype("dedup".to_string()),
        ];

        if self.config. filesystem. auto_unmount {
            options. push(MountOption::AutoUnmount);
        }

        if self.config.filesystem.allow_other {
            options.push(MountOption::AllowOther);
        }

        if self.config.filesystem.read_only {
            options.push(MountOption::RO);
        }

        let fuse_fs = FuseFilesystem:: new(
            Arc::clone(&self.storage),
            Arc::clone(&self.inodes),
            Arc::clone(&self.snapshots),
            self.config.clone(),
        );

        fuser::mount2(fuse_fs, mountpoint, &options)
            .map_err(|e| crate::error::DedupError::Filesystem(format!("Mount failed: {}", e)))?;

        Ok(())
    }

    /// Get storage manager
    pub fn storage(&self) -> &Arc<StorageManager> {
        &self. storage
    }

    /// Get snapshot manager
    pub fn snapshots(&self) -> &Arc<SnapshotManager> {
        &self.snapshots
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn test_config() -> Config {
        let temp_dir = TempDir::new().unwrap();
        let mut config = Config::default();
        config.storage.path = temp_dir.path().to_path_buf();
        config. crypto.enabled = false;
        config. compression.enabled = false;
        config
    }

    #[test]
    fn test_filesystem_creation() {
        let config = test_config();
        let fs = DedupFilesystem:: new(config).unwrap();

        // Root inode should exist
        let root = fs.storage().metadata().get(crate::ROOT_INODE).unwrap();
        assert_eq!(root.ino, crate::ROOT_INODE);
        assert!(root.mode & libc::S_IFDIR != 0);
    }
}