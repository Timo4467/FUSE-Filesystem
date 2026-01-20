//!  Deduplicating FUSE Filesystem Library
//!
//! This library implements a content-addressable, deduplicating FUSE filesystem
//! with transparent compression (zstd) and encryption (AES-256-GCM).
//!
//! # Features
//!
//! - Content-addressable storage (Git-like)
//! - Transparent compression using zstd
//! - Encryption using AES-256-GCM
//! - Copy-on-Write snapshots
//! - B-Tree indexing for fast lookups
//! - Inline deduplication
//! - Concurrent access with fine-grained locking
//! 
//! # Architecture
//!
//! The filesystem is organized in layers:
//!
//! 1. FUSE Layer:  Handles FUSE protocol and translates to filesystem operations
//! 2. Filesystem Layer: Manages inodes, directories, and file operations
//! 3. Deduplication Layer: Chunks data and performs deduplication
//! 4. Compression Layer: Compresses/decompresses data transparently
//! 5. Encryption Layer: Encrypts/decrypts data at rest
//! 6. Storage Layer: Content-addressable storage backend
//! 7. Index Layer: B-Tree index for fast hash lookups
//!
//! # Example
//!
//! ```no_run
//! use dedup_fuse::{Config, DedupFilesystem};
//! use std::path::PathBuf;
//! 
//! let mut config = Config::default();
//! config.storage.path = PathBuf::from("./storage");
//! config.crypto.key = vec![0u8; 32];
//! config.validate().unwrap();
//!
//! let fs = DedupFilesystem::new(config).unwrap();
//! // Mount the filesystem
//! ```

pub mod cache;
pub mod compression;
pub mod config;
pub mod crypto;
pub mod error;
pub mod filesystem;
pub mod index;
pub mod snapshot;
pub mod storage;
pub mod utils;

// Re-export commonly used types
pub use config::{
    CacheConfig, ChunkingStrategy, CompressionConfig, Config, CryptoConfig, DedupConfig,
    FilesystemConfig, StorageConfig,
};
pub use error::{DedupError, Result};
pub use filesystem::DedupFilesystem;

/// Library version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Minimum supported FUSE protocol version
pub const MIN_FUSE_VERSION: u32 = 7;

/// Default block size for I/O operations
pub const BLOCK_SIZE: usize = 4096;

/// Maximum filename length
pub const MAX_FILENAME_LEN: usize = 255;

/// Root inode number
pub const ROOT_INODE: u64 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        assert!(!VERSION.is_empty());
    }

    #[test]
    fn test_constants() {
        assert_eq!(ROOT_INODE, 1);
        assert_eq!(BLOCK_SIZE, 4096);
        assert_eq!(MAX_FILENAME_LEN, 255);
    }
}