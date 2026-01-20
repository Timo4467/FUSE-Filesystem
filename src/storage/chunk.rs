//!  Chunking strategies for deduplication.
//!
//! Implements fixed-size, content-defined, and FastCDC chunking. 

use crate::config::{ChunkingStrategy, DedupConfig};
use crate::error::Result;
use crate::utils;

/// A chunk of data
#[derive(Debug, Clone)]
pub struct Chunk {
    /// Chunk data
    pub data: Vec<u8>,

    /// BLAKE3 hash of the chunk
    pub hash: [u8; 32],

    /// Offset in original file
    pub offset: usize,
}

impl Chunk {
    /// Create a new chunk
    pub fn new(data: Vec<u8>, offset: usize) -> Self {
        let hash = utils::hash_data(&data);
        Self { data, hash, offset }
    }
}

/// Chunk strategy trait
pub trait ChunkStrategy:  Send + Sync {
    /// Split data into chunks
    fn chunk(&self, data: &[u8]) -> Result<Vec<Chunk>>;
}

/// Main chunker
pub struct Chunker {
    strategy: Box<dyn ChunkStrategy>,
}

impl Chunker {
    /// Create a new chunker
    pub fn new(config: DedupConfig) -> Self {
        let strategy:  Box<dyn ChunkStrategy> = match config.chunking {
            ChunkingStrategy::Fixed => Box::new(FixedChunker::new(config.avg_chunk_size)),
            ChunkingStrategy::ContentDefined => Box::new(ContentDefinedChunker::new(
                config.min_chunk_size,
                config.avg_chunk_size,
                config.max_chunk_size,
            )),
            ChunkingStrategy::FastCDC => Box::new(FastCDCChunker::new(
                config.min_chunk_size,
                config.avg_chunk_size,
                config.max_chunk_size,
            )),
        };

        Self { strategy }
    }

    /// Chunk data
    pub fn chunk(&self, data: &[u8]) -> Result<Vec<Chunk>> {
        self.strategy.chunk(data)
    }
}

/// Fixed-size chunking
struct FixedChunker {
    chunk_size: usize,
}

impl FixedChunker {
    fn new(chunk_size: usize) -> Self {
        Self { chunk_size }
    }
}

impl ChunkStrategy for FixedChunker {
    fn chunk(&self, data: &[u8]) -> Result<Vec<Chunk>> {
        let mut chunks = Vec::new();
        let mut offset = 0;

        while offset < data.len() {
            let end = (offset + self.chunk_size).min(data.len());
            let chunk_data = data[offset..end].to_vec();
            chunks.push(Chunk::new(chunk_data, offset));
            offset = end;
        }

        Ok(chunks)
    }
}

/// Content-defined chunking (Rabin fingerprinting)
struct ContentDefinedChunker {
    min_size: usize,
    avg_size: usize,
    max_size: usize,
    mask: u64,
}

impl ContentDefinedChunker {
    fn new(min_size:  usize, avg_size: usize, max_size: usize) -> Self {
        // Calculate mask for average chunk size
        let bits = (avg_size as f64).log2() as u32;
        let mask = (1u64 << bits) - 1;

        Self {
            min_size,
            avg_size,
            max_size,
            mask,
        }
    }

    fn rolling_hash(&self, window: &[u8]) -> u64 {
        let mut hash = 0u64;
        for &byte in window {
            hash = hash.wrapping_mul(31).wrapping_add(byte as u64);
        }
        hash
    }
}

impl ChunkStrategy for ContentDefinedChunker {
    fn chunk(&self, data: &[u8]) -> Result<Vec<Chunk>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        let mut chunks = Vec::new();
        let mut offset = 0;
        let window_size = 48;

        while offset < data.len() {
            let start = offset;
            let mut end = (offset + self.min_size).min(data.len());

            // Search for chunk boundary
            while end < data.len() && (end - start) < self.max_size {
                if end >= window_size {
                    let window = &data[end - window_size..end];
                    let hash = self.rolling_hash(window);

                    if (hash & self.mask) == 0 {
                        break; // Found chunk boundary
                    }
                }
                end += 1;
            }

            // Ensure we don't exceed max size
            end = end.min(start + self.max_size).min(data.len());

            let chunk_data = data[start.. end].to_vec();
            chunks.push(Chunk::new(chunk_data, start));
            offset = end;
        }

        Ok(chunks)
    }
}

/// FastCDC chunking
struct FastCDCChunker {
    min_size: usize,
    avg_size: usize,
    max_size: usize,
    mask_s: u64,
    mask_l: u64,
}

impl FastCDCChunker {
    fn new(min_size: usize, avg_size:  usize, max_size: usize) -> Self {
        let bits = (avg_size as f64).log2() as u32;
        let mask_s = (1u64 << (bits + 1)) - 1;
        let mask_l = (1u64 << (bits - 1)) - 1;

        Self {
            min_size,
            avg_size,
            max_size,
            mask_s,
            mask_l,
        }
    }

    fn gear_hash(&self, byte: u8) -> u64 {
        // Gear hash table (pattern repeated to fill 256 entries)
        static GEAR: [u64; 256] = [
            0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9,
            0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18,
            0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989,
            0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b,
            0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764,
            0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087,
            0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e,
            0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1,
            0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9,
            0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18,
            0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989,
            0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b,
            0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764,
            0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087,
            0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e,
            0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1,
            0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9,
            0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18,
            0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989,
            0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b,
            0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764,
            0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087,
            0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e,
            0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1,
            0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9,
            0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18,
            0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989,
            0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b,
            0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764,
            0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087,
            0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e,
            0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1,
            0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9,
            0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18,
            0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989,
            0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b,
            0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764,
            0x3c527843, 0x0f124da1, 0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087,
            0x530f8afb, 0x474536b9, 0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e,
            0x074ec5d3, 0x3af39d18, 0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1,
            0x5c95c078, 0x22408989, 0x2d48a214, 0x12842087, 0x530f8afb, 0x474536b9,
            0x2963b4f1, 0x44cb738b, 0x4ea7403d, 0x4d606b6e, 0x074ec5d3, 0x3af39d18,
            0x1d3a0b32, 0x2b0e1764, 0x3c527843, 0x0f124da1,
        ];
        GEAR[byte as usize]
    }
}

impl ChunkStrategy for FastCDCChunker {
    fn chunk(&self, data:  &[u8]) -> Result<Vec<Chunk>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        let mut chunks = Vec::new();
        let mut offset = 0;

        while offset < data.len() {
            let start = offset;
            let mut hash = 0u64;
            let mut pos = start;

            // Process until chunk boundary
            while pos < data. len() && (pos - start) < self.max_size {
                hash = (hash << 1).wrapping_add(self.gear_hash(data[pos]));

                if pos - start >= self.min_size {
                    let mask = if pos - start < self.avg_size {
                        self.mask_s
                    } else {
                        self.mask_l
                    };

                    if (hash & mask) == 0 {
                        break;
                    }
                }

                pos += 1;
            }

            let end = if pos == start { start + 1 } else { pos };
            let chunk_data = data[start..end. min(data.len())].to_vec();
            chunks.push(Chunk::new(chunk_data, start));
            offset = end;
        }

        Ok(chunks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fixed_chunking() {
        let chunker = FixedChunker::new(10);
        let data = b"Hello, World!  This is a test. ";

        let chunks = chunker.chunk(data).unwrap();
        assert!(chunks.len() > 1);

        for chunk in &chunks[.. chunks.len() - 1] {
            assert_eq!(chunk. data. len(), 10);
        }
    }

    #[test]
    fn test_content_defined_chunking() {
        let chunker = ContentDefinedChunker::new(512, 4096, 16384);
        let data = vec![0x42u8; 100000];

        let chunks = chunker.chunk(&data).unwrap();
        assert!(chunks.len() > 1);

        for chunk in &chunks {
            assert!(chunk.data.len() >= 512 || chunk.offset + chunk.data.len() == data.len());
            assert!(chunk.data.len() <= 16384);
        }
    }

    #[test]
    fn test_fastcdc_chunking() {
        let chunker = FastCDCChunker::new(2048, 8192, 32768);
        let data = vec![0x55u8; 100000];

        let chunks = chunker.chunk(&data).unwrap();
        assert!(chunks.len() > 1);

        for chunk in &chunks {
            assert!(chunk. data.len() >= 2048 || chunk.offset + chunk. data.len() == data.len());
            assert!(chunk.data.len() <= 32768);
        }
    }

    #[test]
    fn test_chunk_hashes() {
        let chunker = FixedChunker::new(100);
        let data = b"Test data for hashing";

        let chunks = chunker.chunk(data).unwrap();

        for chunk in chunks {
            assert_eq!(chunk.hash. len(), 32);
            assert_eq!(chunk.hash, utils::hash_data(&chunk.data));
        }
    }

    #[test]
    fn test_empty_data() {
        let chunker = FixedChunker::new(100);
        let chunks = chunker.chunk(b"").unwrap();
        assert_eq!(chunks.len(), 0);
    }
}