//! Configuration structures for the deduplicating FUSE filesystem.
//! 
//! This module defines all configuration parameters for the filesystem,
//! including storage, encryption, compression, and performance tuning options.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::error::{DedupError, Result};

/// Main configuration for the deduplicating filesystem
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Storage backend configuration
    pub storage: StorageConfig,

    /// Encryption configuration
    pub crypto: CryptoConfig,

    /// Compression configuration
    pub compression: CompressionConfig,

    /// Cache configuration
    pub cache: CacheConfig,

    /// Deduplication configuration
    pub dedup: DedupConfig,

    /// Filesystem configuration
    pub filesystem: FilesystemConfig,
}

/// Storage backend configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    /// Path to the storage directory
    pub path: PathBuf,

    /// Maximum storage size in bytes (0 = unlimited)
    pub max_size: u64,

    /// Sync writes to disk immediately
    pub sync_writes: bool,

    /// Number of shards for parallel access
    pub num_shards:  usize,
}

/// Cryptography configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CryptoConfig {
    /// Encryption enabled
    pub enabled: bool,

    /// Encryption key (32 bytes for AES-256)
    #[serde(skip)]
    pub key: Vec<u8>,

    /// Key derivation iterations (for password-based keys)
    pub kdf_iterations: u32,

    /// Salt for key derivation
    pub salt:  Vec<u8>,
}

/// Compression configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompressionConfig {
    /// Compression enabled
    pub enabled: bool,

    /// Compression level (1-22 for zstd, 3 recommended)
    pub level: i32,

    /// Minimum file size to compress (bytes)
    pub min_size: u64,

    /// Skip compression for incompressible data
    pub adaptive: bool,
}

/// Cache configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    /// Maximum cache size in bytes
    pub max_size: u64,

    /// Maximum number of cached entries
    pub max_entries: usize,

    /// Time-to-live for cache entries in seconds
    pub ttl_seconds: u64,

    /// Enable metadata caching
    pub metadata_cache: bool,

    /// Enable data block caching
    pub block_cache: bool,
}

/// Deduplication configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupConfig {
    /// Chunking strategy
    pub chunking:  ChunkingStrategy,

    /// Minimum chunk size in bytes
    pub min_chunk_size: usize,

    /// Average chunk size in bytes (for content-defined chunking)
    pub avg_chunk_size: usize,

    /// Maximum chunk size in bytes
    pub max_chunk_size: usize,

    /// Enable inline deduplication (vs. post-process)
    pub inline: bool,
}

/// Filesystem configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemConfig {
    /// Read-only mode
    pub read_only: bool,

    /// Allow other users to access the filesystem
    pub allow_other: bool,

    /// Auto-unmount on process exit
    pub auto_unmount:  bool,

    /// Default file permissions (octal)
    pub default_file_mode: u32,

    /// Default directory permissions (octal)
    pub default_dir_mode: u32,

    /// Maximum file size in bytes
    pub max_file_size: u64,

    /// Maximum number of inodes
    pub max_inodes: u64,
}

/// Chunking strategy for deduplication
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChunkingStrategy {
    /// Fixed-size chunks
    Fixed,

    /// Content-defined chunking (Rabin fingerprinting)
    ContentDefined,

    /// FastCDC (Fast Content-Defined Chunking)
    FastCDC,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            storage: StorageConfig:: default(),
            crypto: CryptoConfig::default(),
            compression: CompressionConfig::default(),
            cache: CacheConfig:: default(),
            dedup: DedupConfig::default(),
            filesystem: FilesystemConfig::default(),
        }
    }
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            path: PathBuf::from("./dedup-storage"),
            max_size:  0,
            sync_writes: false,
            num_shards:  256,
        }
    }
}

impl Default for CryptoConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            key: Vec::new(),
            kdf_iterations: 100_000,
            salt: vec![0u8; 32],
        }
    }
}

impl Default for CompressionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            level: 3,
            min_size: 4096,
            adaptive: true,
        }
    }
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_size: 256 * 1024 * 1024, // 256 MB
            max_entries: 10_000,
            ttl_seconds: 300,
            metadata_cache: true,
            block_cache: true,
        }
    }
}

impl Default for DedupConfig {
    fn default() -> Self {
        Self {
            chunking: ChunkingStrategy::FastCDC,
            min_chunk_size: 4 * 1024,       // 4 KB
            avg_chunk_size: 16 * 1024,      // 16 KB
            max_chunk_size: 64 * 1024,      // 64 KB
            inline:  true,
        }
    }
}

impl Default for FilesystemConfig {
    fn default() -> Self {
        Self {
            read_only: false,
            allow_other: false,
            auto_unmount:  true,
            default_file_mode: 0o644,
            default_dir_mode: 0o755,
            max_file_size: 1024 * 1024 * 1024 * 1024, // 1 TB
            max_inodes: 1_000_000,
        }
    }
}

impl Config {
    /// Validate configuration
    pub fn validate(&self) -> Result<()> {
        // Validate crypto config
        if self.crypto.enabled && self.crypto.key.is_empty() {
            return Err(DedupError::InvalidConfig(
                "Encryption enabled but no key provided".to_string(),
            ));
        }

        if self.crypto.enabled && self. crypto.key.len() != 32 {
            return Err(DedupError::InvalidKeySize {
                expected: 32,
                actual: self.crypto.key.len(),
            });
        }

        // Validate compression config
        if self.compression.enabled && (self.compression.level < 1 || self.compression.level > 22)
        {
            return Err(DedupError::InvalidConfig(format!(
                "Invalid compression level: {}",
                self.compression.level
            )));
        }

        // Validate dedup config
        if self.dedup.min_chunk_size > self.dedup.avg_chunk_size {
            return Err(DedupError:: InvalidConfig(
                "min_chunk_size must be <= avg_chunk_size".to_string(),
            ));
        }

        if self.dedup.avg_chunk_size > self.dedup.max_chunk_size {
            return Err(DedupError::InvalidConfig(
                "avg_chunk_size must be <= max_chunk_size".to_string(),
            ));
        }

        // Validate cache config
        if self.cache. max_size == 0 && self.cache.max_entries == 0 {
            return Err(DedupError::InvalidConfig(
                "Cache must have either max_size or max_entries set".to_string(),
            ));
        }

        Ok(())
    }

    /// Load configuration from file
    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        let content = std::fs::read(path)?;
        let config:  Config = bincode::deserialize(&content)?;
        config.validate()?;
        Ok(config)
    }

    /// Save configuration to file
    pub fn to_file(&self, path: &std::path::Path) -> Result<()> {
        self.validate()?;
        let content = bincode::serialize(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_is_valid() {
        let mut config = Config::default();
        config.crypto.key = vec![0u8; 32];
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_invalid_crypto_key() {
        let mut config = Config::default();
        config.crypto.key = vec![0u8; 16]; // Wrong size
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_invalid_compression_level() {
        let mut config = Config::default();
        config.crypto.enabled = false;
        config.compression.level = 100;
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_invalid_chunk_sizes() {
        let mut config = Config::default();
        config.crypto.enabled = false;
        config.dedup.min_chunk_size = 100;
        config.dedup. avg_chunk_size = 50;
        assert!(config.validate().is_err());
    }
}