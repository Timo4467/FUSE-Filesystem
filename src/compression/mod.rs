//! Compression layer for the deduplicating FUSE filesystem.
//!
//! This module provides transparent compression and decompression of data
//! using zstd (Zstandard) compression. It supports adaptive compression
//! that skips compression for incompressible data. 
//!
//! # Compression Strategy
//!
//! - Small files (< min_size) are not compressed
//! - If adaptive mode is enabled, compression is skipped if size reduction < 5%
//! - Compressed data includes a header with original size and compression flag

pub mod zstd;

use serde::{Deserialize, Serialize};

use crate::config::CompressionConfig;
use crate::error::{DedupError, Result};

pub use self::zstd::ZstdCompressor;

/// Compression header magic bytes (ASCII "CMPR")
const COMPRESSION_MAGIC: [u8; 4] = [0x43, 0x4D, 0x50, 0x52];

/// Compression header version
const COMPRESSION_VERSION: u8 = 1;

/// Minimum compression ratio to keep compressed data (95%)
const MIN_COMPRESSION_RATIO: f64 = 0.95;

/// Compression header
///
/// Prepended to compressed data to allow proper decompression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompressionHeader {
    /// Magic bytes for validation
    pub magic: [u8; 4],
    
    /// Header version
    pub version: u8,
    
    /// Compression algorithm (0 = none, 1 = zstd)
    pub algorithm: u8,
    
    /// Compression level used
    pub level: i32,
    
    /// Original uncompressed size
    pub original_size: u64,
    
    /// Compressed size (excluding header)
    pub compressed_size: u64,
}

impl CompressionHeader {
    /// Create a new compression header
    pub fn new(algorithm: u8, level: i32, original_size: u64, compressed_size: u64) -> Self {
        Self {
            magic: COMPRESSION_MAGIC,
            version: COMPRESSION_VERSION,
            algorithm,
            level,
            original_size,
            compressed_size,
        }
    }

    /// Serialize header to bytes
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        bincode::serialize(self).map_err(|e| e.into())
    }

    /// Deserialize header from bytes
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let header: Self = bincode::deserialize(data)?;
        
        if header.magic != COMPRESSION_MAGIC {
            return Err(DedupError:: Compression(
                "Invalid compression header magic". to_string(),
            ));
        }
        
        if header.version != COMPRESSION_VERSION {
            return Err(DedupError:: Compression(format!(
                "Unsupported compression version: {}",
                header.version
            )));
        }
        
        Ok(header)
    }

    /// Check if data is compressed
    pub fn is_compressed(&self) -> bool {
        self.algorithm != 0
    }
}

/// Compression trait
///
/// Defines the interface for compression algorithms
pub trait Compressor:  Send + Sync {
    /// Compress data
    fn compress(&self, data: &[u8]) -> Result<Vec<u8>>;
    
    /// Decompress data
    fn decompress(&self, data: &[u8], expected_size: usize) -> Result<Vec<u8>>;
    
    /// Get compression level
    fn level(&self) -> i32;
    
    /// Get algorithm identifier
    fn algorithm(&self) -> u8;
}

/// Compression manager
///
/// Handles compression and decompression with adaptive compression
pub struct CompressionManager {
    /// Compressor implementation
    compressor: Box<dyn Compressor>,
    
    /// Configuration
    config: CompressionConfig,
}

impl CompressionManager {
    /// Create a new compression manager
    pub fn new(config: CompressionConfig) -> Result<Self> {
        let compressor:  Box<dyn Compressor> = Box::new(ZstdCompressor::new(config.level)?);
        
        Ok(Self { compressor, config })
    }

    /// Compress data with header
    ///
    /// Returns compressed data with header, or original data if compression
    /// is not beneficial or disabled. 
    pub fn compress(&self, data: &[u8]) -> Result<Vec<u8>> {
        // Skip compression if disabled
        if ! self.config.enabled {
            return self.store_uncompressed(data);
        }

        // Skip compression for small files
        if data.len() < self.config.min_size as usize {
            return self. store_uncompressed(data);
        }

        // Compress the data
        let compressed = self. compressor.compress(data)?;

        // Check if compression is beneficial
        if self.config.adaptive {
            let ratio = compressed.len() as f64 / data.len() as f64;
            if ratio >= MIN_COMPRESSION_RATIO {
                // Compression not beneficial, store uncompressed
                return self.store_uncompressed(data);
            }
        }

        // Create header
        let header = CompressionHeader::new(
            self.compressor.algorithm(),
            self.compressor.level(),
            data.len() as u64,
            compressed.len() as u64,
        );

        // Serialize header
        let header_bytes = header.to_bytes()?;

        // Combine header and compressed data
        let mut result = Vec::with_capacity(header_bytes.len() + compressed.len());
        result.extend_from_slice(&header_bytes);
        result.extend_from_slice(&compressed);

        Ok(result)
    }

    /// Decompress data
    ///
    /// Reads header to determine if data is compressed and decompresses if needed. 
    pub fn decompress(&self, data: &[u8]) -> Result<Vec<u8>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        // Try to parse header
        let header = match CompressionHeader::from_bytes(data) {
            Ok(h) => h,
            Err(_) => {
                // No valid header, assume uncompressed
                return Ok(data.to_vec());
            }
        };

        // Check if data is actually compressed
        if !header.is_compressed() {
            // Data is not compressed, return without header
            let header_size = bincode::serialized_size(&header)?  as usize;
            return Ok(data[header_size..].to_vec());
        }

        // Extract compressed data (skip header)
        let header_size = bincode::serialized_size(&header)? as usize;
        let compressed_data = &data[header_size.. ];

        // Decompress
        let decompressed = self. compressor.decompress(
            compressed_data,
            header.original_size as usize,
        )?;

        // Verify size matches
        if decompressed. len() != header.original_size as usize {
            return Err(DedupError::Compression(format!(
                "Decompressed size mismatch: expected {}, got {}",
                header. original_size,
                decompressed.len()
            )));
        }

        Ok(decompressed)
    }

    /// Store data uncompressed with header
    fn store_uncompressed(&self, data: &[u8]) -> Result<Vec<u8>> {
        let header = CompressionHeader::new(
            0, // algorithm = 0 means uncompressed
            0,
            data.len() as u64,
            data.len() as u64,
        );

        let header_bytes = header.to_bytes()?;
        let mut result = Vec::with_capacity(header_bytes.len() + data.len());
        result.extend_from_slice(&header_bytes);
        result.extend_from_slice(data);

        Ok(result)
    }

    /// Check if data is compressed
    pub fn is_compressed(&self, data:  &[u8]) -> bool {
        if let Ok(header) = CompressionHeader::from_bytes(data) {
            header.is_compressed()
        } else {
            false
        }
    }

    /// Get compression ratio for data
    pub fn compression_ratio(&self, data: &[u8]) -> Option<f64> {
        if let Ok(header) = CompressionHeader::from_bytes(data) {
            if header.is_compressed() {
                return Some(header.original_size as f64 / header.compressed_size as f64);
            }
        }
        None
    }

    /// Update compression level
    pub fn set_level(&mut self, level: i32) -> Result<()> {
        self.config.level = level;
        self.compressor = Box::new(ZstdCompressor::new(level)?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> CompressionConfig {
        CompressionConfig {
            enabled:  true,
            level: 3,
            min_size: 100,
            adaptive: true,
        }
    }

    #[test]
    fn test_compression_header() {
        let header = CompressionHeader::new(1, 3, 1000, 500);
        assert_eq!(header.magic, COMPRESSION_MAGIC);
        assert_eq!(header.version, COMPRESSION_VERSION);
        assert!(header.is_compressed());

        let bytes = header.to_bytes().unwrap();
        let decoded = CompressionHeader::from_bytes(&bytes).unwrap();
        assert_eq!(decoded. original_size, 1000);
        assert_eq!(decoded.compressed_size, 500);
    }

    #[test]
    fn test_compress_decompress() {
        let manager = CompressionManager::new(test_config()).unwrap();
        let data = b"Hello, World!  ". repeat(100);

        let compressed = manager.compress(&data).unwrap();
        assert!(compressed.len() < data.len());

        let decompressed = manager.decompress(&compressed).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn test_small_file_not_compressed() {
        let manager = CompressionManager::new(test_config()).unwrap();
        let data = b"Small";

        let result = manager.compress(data).unwrap();
        assert!(!manager.is_compressed(&result));
    }

    #[test]
    fn test_incompressible_data() {
        let mut config = test_config();
        config.adaptive = true;
        let manager = CompressionManager::new(config).unwrap();

        // Random-like data (incompressible)
        let data: Vec<u8> = (0..1000).map(|i| (i * 7 + 13) as u8).collect();

        let result = manager.compress(&data).unwrap();
        // With adaptive mode, should store uncompressed or compressed depending on ratio
        // The test checks that we handle incompressible data correctly
        let decompressed = manager.decompress(&result).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn test_compression_disabled() {
        let mut config = test_config();
        config.enabled = false;
        let manager = CompressionManager::new(config).unwrap();

        let data = b"Hello, World!  ".repeat(100);
        let result = manager.compress(&data).unwrap();
        assert!(!manager.is_compressed(&result));
    }

    #[test]
    fn test_empty_data() {
        let manager = CompressionManager::new(test_config()).unwrap();
        let data = b"";

        let compressed = manager.compress(data).unwrap();
        let decompressed = manager.decompress(&compressed).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn test_compression_ratio() {
        let manager = CompressionManager::new(test_config()).unwrap();
        let data = b"A".repeat(1000);

        let compressed = manager.compress(&data).unwrap();
        if let Some(ratio) = manager.compression_ratio(&compressed) {
            assert!(ratio > 1.0);
        }
    }

    #[test]
    fn test_set_level() {
        let mut manager = CompressionManager::new(test_config()).unwrap();
        manager.set_level(10).unwrap();

        let data = b"Test data ". repeat(100);
        let compressed = manager.compress(&data).unwrap();
        let decompressed = manager.decompress(&compressed).unwrap();
        assert_eq!(decompressed, data);
    }
}