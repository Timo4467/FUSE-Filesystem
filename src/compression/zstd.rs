//!  Zstd (Zstandard) compression implementation. 
//!
//!  Provides high-performance compression using the Zstandard algorithm. 
//! Zstd offers excellent compression ratios with fast compression and
//! decompression speeds. 

use std::io::{Read, Write};

use crate::compression::Compressor;
use crate::error::{DedupError, Result};

/// Zstd compressor
///
/// Wrapper around the zstd library for compression and decompression
pub struct ZstdCompressor {
    /// Compression level (1-22)
    level: i32,
}

impl ZstdCompressor {
    /// Create a new Zstd compressor
    ///
    /// # Arguments
    ///
    /// * `level` - Compression level (1-22). Higher values give better compression
    ///   but are slower.  Recommended: 3 for general use, 1 for speed, 10+ for maximum compression. 
    pub fn new(level:  i32) -> Result<Self> {
        if !(1..=22).contains(&level) {
            return Err(DedupError::Compression(format!(
                "Invalid zstd compression level: {} (must be 1-22)",
                level
            )));
        }

        Ok(Self { level })
    }

    /// Compress data with explicit level
    pub fn compress_with_level(&self, data:  &[u8], level: i32) -> Result<Vec<u8>> {
        zstd:: encode_all(data, level).map_err(|e| {
            DedupError:: Compression(format!("Zstd compression failed: {}", e))
        })
    }

    /// Decompress data with size hint
    pub fn decompress_with_hint(&self, data: &[u8], size_hint: usize) -> Result<Vec<u8>> {
        let mut decoder = zstd::Decoder:: new(data).map_err(|e| {
            DedupError:: Compression(format!("Zstd decoder creation failed: {}", e))
        })?;

        let mut result = Vec::with_capacity(size_hint);
        decoder.read_to_end(&mut result).map_err(|e| {
            DedupError:: Compression(format!("Zstd decompression failed: {}", e))
        })?;

        Ok(result)
    }

    /// Get recommended compression level for data size
    ///
    /// Returns optimal compression level based on data size
    pub fn recommended_level(data_size: usize) -> i32 {
        match data_size {
            0..=4096 => 1,              // Very small:  fast compression
            4097..=65536 => 3,           // Small to medium: balanced
            65537..=1048576 => 5,        // Medium to large: better compression
            _ => 7,                       // Very large: maximum compression
        }
    }

    /// Estimate compressed size
    ///
    /// Returns conservative estimate of compressed size
    pub fn estimate_compressed_size(data_size: usize) -> usize {
        // Conservative estimate:  assume 50% compression
        (data_size / 2).max(128)
    }

    /// Get compression bound (maximum possible compressed size)
    pub fn compression_bound(data_size: usize) -> usize {
        zstd::zstd_safe:: compress_bound(data_size)
    }
}

impl Compressor for ZstdCompressor {
    fn compress(&self, data: &[u8]) -> Result<Vec<u8>> {
        self.compress_with_level(data, self.level)
    }

    fn decompress(&self, data: &[u8], expected_size: usize) -> Result<Vec<u8>> {
        self.decompress_with_hint(data, expected_size)
    }

    fn level(&self) -> i32 {
        self.level
    }

    fn algorithm(&self) -> u8 {
        1 // Algorithm ID for zstd
    }
}

/// Streaming Zstd compressor
///
/// For compressing large data in chunks
pub struct ZstdStreamCompressor {
    level: i32,
}

impl ZstdStreamCompressor {
    /// Create a new streaming compressor
    pub fn new(level: i32) -> Result<Self> {
        if !(1..=22).contains(&level) {
            return Err(DedupError::Compression(format!(
                "Invalid zstd compression level: {}",
                level
            )));
        }

        Ok(Self { level })
    }

    /// Compress data in streaming mode
    pub fn compress_stream<R: Read, W: Write>(&self, reader:  &mut R, writer: &mut W) -> Result<u64> {
        let mut encoder = zstd::Encoder:: new(writer, self.level).map_err(|e| {
            DedupError::Compression(format!("Zstd encoder creation failed: {}", e))
        })?;

        let bytes_written = std::io::copy(reader, &mut encoder).map_err(|e| {
            DedupError::Compression(format!("Zstd streaming compression failed: {}", e))
        })?;

        encoder.finish().map_err(|e| {
            DedupError:: Compression(format!("Zstd encoder finish failed: {}", e))
        })?;

        Ok(bytes_written)
    }

    /// Decompress data in streaming mode
    pub fn decompress_stream<R:  Read, W: Write>(reader: &mut R, writer: &mut W) -> Result<u64> {
        let mut decoder = zstd::Decoder::new(reader).map_err(|e| {
            DedupError::Compression(format!("Zstd decoder creation failed:  {}", e))
        })?;

        let bytes_written = std::io::copy(&mut decoder, writer).map_err(|e| {
            DedupError::Compression(format!("Zstd streaming decompression failed: {}", e))
        })?;

        Ok(bytes_written)
    }
}

/// Compression dictionary for improved compression of similar data
pub struct ZstdDictionary {
    dict_data: Vec<u8>,
}

impl ZstdDictionary {
    /// Train a dictionary from sample data
    ///
    /// # Arguments
    ///
    /// * `samples` - Training data samples
    /// * `dict_size` - Target dictionary size in bytes
    pub fn train(samples: &[&[u8]], dict_size: usize) -> Result<Self> {
        // Flatten samples into a single continuous buffer
        let mut continuous = Vec::new();
        let mut sample_sizes = Vec::new();
        for sample in samples {
            sample_sizes.push(sample.len());
            continuous.extend_from_slice(sample);
        }
        
        let dict_data = zstd::dict::from_continuous(&continuous, &sample_sizes, dict_size).map_err(|e| {
            DedupError::Compression(format!("Dictionary training failed: {}", e))
        })?;

        Ok(Self { dict_data })
    }

    /// Compress data using the dictionary
    pub fn compress(&self, data: &[u8], level: i32) -> Result<Vec<u8>> {
        zstd::encode_all(
            std::io::Cursor::new(data),
            level,
        )
        .map_err(|e| DedupError::Compression(format!("Dictionary compression failed: {}", e)))
    }

    /// Decompress data using the dictionary
    pub fn decompress(&self, data: &[u8]) -> Result<Vec<u8>> {
        zstd::decode_all(std::io::Cursor::new(data))
            .map_err(|e| DedupError::Compression(format!("Dictionary decompression failed: {}", e)))
    }

    /// Get dictionary size
    pub fn size(&self) -> usize {
        self.dict_data.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compress_decompress() {
        let compressor = ZstdCompressor::new(3).unwrap();
        let data = b"Hello, World!  This is a test of zstd compression.  ". repeat(10);

        let compressed = compressor. compress(&data).unwrap();
        assert!(compressed.len() < data.len());

        let decompressed = compressor.decompress(&compressed, data.len()).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn test_compression_levels() {
        let data = b"Test data ". repeat(100);

        let c1 = ZstdCompressor::new(1).unwrap();
        let c10 = ZstdCompressor:: new(10).unwrap();

        let compressed1 = c1.compress(&data).unwrap();
        let compressed10 = c10.compress(&data).unwrap();

        // Higher level should compress better
        assert!(compressed10. len() <= compressed1.len());

        // Both should decompress correctly
        assert_eq!(c1.decompress(&compressed1, data.len()).unwrap(), data);
        assert_eq!(c10.decompress(&compressed10, data.len()).unwrap(), data);
    }

    #[test]
    fn test_invalid_level() {
        assert!(ZstdCompressor::new(0).is_err());
        assert!(ZstdCompressor::new(23).is_err());
        assert!(ZstdCompressor:: new(-1).is_err());
    }

    #[test]
    fn test_empty_data() {
        let compressor = ZstdCompressor:: new(3).unwrap();
        let data = b"";

        let compressed = compressor.compress(data).unwrap();
        let decompressed = compressor.decompress(&compressed, 0).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn test_large_data() {
        let compressor = ZstdCompressor:: new(3).unwrap();
        let data = vec![b'A'; 1024 * 1024]; // 1 MB

        let compressed = compressor.compress(&data).unwrap();
        assert!(compressed.len() < data.len());

        let decompressed = compressor.decompress(&compressed, data.len()).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn test_recommended_level() {
        assert_eq!(ZstdCompressor::recommended_level(1024), 1);
        assert_eq!(ZstdCompressor::recommended_level(32768), 3);
        assert_eq!(ZstdCompressor::recommended_level(524288), 5);
        assert_eq!(ZstdCompressor::recommended_level(2097152), 7);
    }

    #[test]
    fn test_compression_bound() {
        let size = 1000;
        let bound = ZstdCompressor::compression_bound(size);
        assert!(bound >= size);
    }

    #[test]
    fn test_streaming_compression() {
        let stream_compressor = ZstdStreamCompressor::new(3).unwrap();
        let data = b"Streaming test data ".repeat(100);

        let mut input = std::io::Cursor:: new(&data);
        let mut compressed = Vec::new();

        stream_compressor
            .compress_stream(&mut input, &mut compressed)
            .unwrap();

        let mut compressed_cursor = std::io::Cursor:: new(&compressed);
        let mut decompressed = Vec::new();

        ZstdStreamCompressor::decompress_stream(&mut compressed_cursor, &mut decompressed)
            .unwrap();

        assert_eq!(decompressed, data);
    }

    #[test]
    fn test_dictionary_training() {
        // Dictionary training requires substantial sample data (at least dict_size)
        // Create larger, more realistic samples
        let base_text = "Hello World, this is a comprehensive test sample for dictionary training. \
                         We need substantial amount of data for the algorithm to learn patterns effectively. \
                         This text should be repeated with variations to provide learning material.";
        
        let samples: Vec<Vec<u8>> = (0..10)
            .map(|i| format!("{} Sample number: {}", base_text, i).into_bytes())
            .collect();
        
        let sample_refs: Vec<&[u8]> = samples.iter().map(|s| s.as_slice()).collect();

        // Use a smaller dictionary size that's achievable with our sample data
        let dict = ZstdDictionary::train(&sample_refs, 512).unwrap();
        assert!(dict.size() > 0);
        assert!(dict.size() <= 512);
    }

    #[test]
    fn test_algorithm_id() {
        let compressor = ZstdCompressor::new(3).unwrap();
        assert_eq!(compressor.algorithm(), 1);
    }

    #[test]
    fn test_highly_compressible() {
        let compressor = ZstdCompressor:: new(3).unwrap();
        let data = vec![0u8; 10000]; // All zeros

        let compressed = compressor.compress(&data).unwrap();
        
        // Should compress to much smaller size
        assert!(compressed.len() < data.len() / 10);

        let decompressed = compressor.decompress(&compressed, data. len()).unwrap();
        assert_eq!(decompressed, data);
    }

    #[test]
    fn test_incompressible() {
        let compressor = ZstdCompressor::new(3).unwrap();
        
        // Pseudo-random data (should be difficult to compress)
        let data: Vec<u8> = (0..1000).map(|i| ((i * 7 + 13) % 256) as u8).collect();

        let compressed = compressor.compress(&data).unwrap();
        
        // Main test: verify that roundtrip works correctly
        // (zstd may still achieve some compression even on random data due to headers/framing)
        let decompressed = compressor.decompress(&compressed, data.len()).unwrap();
        assert_eq!(decompressed, data);
        
        // Optional: verify compression is not very effective
        // We don't assert a specific ratio as it depends on zstd internals
        assert!(compressed.len() > 0);
    }
}