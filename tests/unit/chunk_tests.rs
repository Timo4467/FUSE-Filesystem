//!  Unit tests for chunking strategies.

use dedup_fuse::config::{ChunkingStrategy, DedupConfig};
use dedup_fuse::storage::Chunker;

fn test_config(strategy: ChunkingStrategy) -> DedupConfig {
    DedupConfig {
        chunking:  strategy,
        min_chunk_size: 2 * 1024,     // 2 KB
        avg_chunk_size: 8 * 1024,     // 8 KB
        max_chunk_size: 32 * 1024,    // 32 KB
        inline:  true,
    }
}

#[test]
fn test_fixed_chunking() {
    let config = test_config(ChunkingStrategy::Fixed);
    let chunker = Chunker::new(config.clone());

    let data = vec![0x42u8; 100_000];
    let chunks = chunker.chunk(&data).unwrap();

    // All chunks except last should be avg_chunk_size
    for chunk in &chunks[..chunks.len() - 1] {
        assert_eq!(chunk. data.len(), config.avg_chunk_size);
    }

    // Last chunk can be smaller
    assert!(chunks.last().unwrap().data.len() <= config.avg_chunk_size);

    // Total size should match
    let total_size:  usize = chunks.iter().map(|c| c.data. len()).sum();
    assert_eq!(total_size, data.len());
}

#[test]
fn test_content_defined_chunking() {
    let config = test_config(ChunkingStrategy::ContentDefined);
    let chunker = Chunker::new(config.clone());

    let data = vec![0x55u8; 100_000];
    let chunks = chunker. chunk(&data).unwrap();

    // Verify chunk size constraints
    for chunk in &chunks {
        assert!(chunk.data. len() >= config.min_chunk_size 
            || chunk.offset + chunk.data.len() == data.len());
        assert!(chunk.data.len() <= config.max_chunk_size);
    }

    // Total size should match
    let total_size: usize = chunks.iter().map(|c| c.data.len()).sum();
    assert_eq!(total_size, data.len());
}

#[test]
fn test_fastcdc_chunking() {
    let config = test_config(ChunkingStrategy::FastCDC);
    let chunker = Chunker::new(config. clone());

    let data = vec![0xAAu8; 100_000];
    let chunks = chunker.chunk(&data).unwrap();

    // Verify chunk size constraints
    for chunk in &chunks {
        assert!(chunk.data. len() >= config.min_chunk_size 
            || chunk. offset + chunk.data.len() == data.len());
        assert!(chunk.data.len() <= config.max_chunk_size);
    }

    // Total size should match
    let total_size: usize = chunks.iter().map(|c| c.data.len()).sum();
    assert_eq!(total_size, data.len());
}

#[test]
fn test_chunk_hashes_unique() {
    let config = test_config(ChunkingStrategy:: Fixed);
    let chunker = Chunker::new(config);

    let data = b"Hello, World!  This is test data for chunking.";
    let chunks = chunker.chunk(data).unwrap();

    // Each chunk should have a valid hash
    for chunk in &chunks {
        assert_eq!(chunk.hash. len(), 32);
        
        // Hash should match chunk data
        let expected_hash = dedup_fuse::utils::hash_data(&chunk.data);
        assert_eq!(chunk.hash, expected_hash);
    }
}

#[test]
fn test_chunk_offsets() {
    let config = test_config(ChunkingStrategy::Fixed);
    let chunker = Chunker::new(config);

    let data = vec![0u8; 50_000];
    let chunks = chunker.chunk(&data).unwrap();

    // Verify offsets are continuous
    let mut expected_offset = 0;
    for chunk in &chunks {
        assert_eq!(chunk.offset, expected_offset);
        expected_offset += chunk.data.len();
    }

    assert_eq!(expected_offset, data.len());
}

#[test]
fn test_empty_data() {
    let config = test_config(ChunkingStrategy::Fixed);
    let chunker = Chunker::new(config);

    let data = b"";
    let chunks = chunker.chunk(data).unwrap();

    assert_eq!(chunks.len(), 0);
}

#[test]
fn test_small_data() {
    let config = test_config(ChunkingStrategy::Fixed);
    let chunker = Chunker::new(config. clone());

    // Data smaller than chunk size
    let data = vec![0xFFu8; 100];
    let chunks = chunker. chunk(&data).unwrap();

    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].data.len(), data.len());
}

#[test]
fn test_chunking_deterministic() {
    let config = test_config(ChunkingStrategy::Fixed);
    let chunker = Chunker::new(config);

    let data = vec![0x42u8; 10_000];
    
    let chunks1 = chunker.chunk(&data).unwrap();
    let chunks2 = chunker.chunk(&data).unwrap();

    // Same data should produce same chunks
    assert_eq!(chunks1.len(), chunks2.len());
    
    for (c1, c2) in chunks1.iter().zip(chunks2.iter()) {
        assert_eq!(c1.hash, c2.hash);
        assert_eq!(c1.data, c2.data);
        assert_eq!(c1.offset, c2.offset);
    }
}

#[test]
fn test_different_data_different_chunks() {
    let config = test_config(ChunkingStrategy::Fixed);
    let chunker = Chunker::new(config);

    let data1 = vec![0x11u8; 10_000];
    let data2 = vec![0x22u8; 10_000];

    let chunks1 = chunker.chunk(&data1).unwrap();
    let chunks2 = chunker.chunk(&data2).unwrap();

    // Different data should produce different hashes
    assert_eq!(chunks1.len(), chunks2.len());
    
    for (c1, c2) in chunks1.iter().zip(chunks2.iter()) {
        assert_ne!(c1.hash, c2.hash);
    }
}

#[test]
fn test_chunk_boundary_detection() {
    let config = test_config(ChunkingStrategy:: ContentDefined);
    let chunker = Chunker::new(config);

    // Create data with repeating pattern
    let mut data = Vec::new();
    for _ in 0..100 {
        data.extend_from_slice(b"AAAABBBBCCCCDDDD");
    }

    let chunks = chunker.chunk(&data).unwrap();

    // Should create multiple chunks
    assert!(chunks.len() > 1);

    // Reconstruct data from chunks
    let mut reconstructed = Vec::new();
    for chunk in &chunks {
        reconstructed.extend_from_slice(&chunk.data);
    }

    assert_eq!(reconstructed, data);
}

#[test]
fn test_large_file_chunking() {
    let config = test_config(ChunkingStrategy::FastCDC);
    let chunker = Chunker::new(config);

    // 10 MB file
    let data = vec![0x33u8; 10 * 1024 * 1024];
    let chunks = chunker.chunk(&data).unwrap();

    assert!(chunks.len() > 100); // Should create many chunks

    // Verify total size
    let total_size:  usize = chunks.iter().map(|c| c.data. len()).sum();
    assert_eq!(total_size, data. len());
}