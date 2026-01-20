//! Unit tests for compression layer. 

use dedup_fuse::compression::{CompressionManager, ZstdCompressor, Compressor};
use dedup_fuse::config::CompressionConfig;

fn test_config() -> CompressionConfig {
    CompressionConfig {
        enabled: true,
        level: 3,
        min_size: 128,
        adaptive:  true,
    }
}

#[test]
fn test_compress_decompress_small() {
    let manager = CompressionManager::new(test_config()).unwrap();
    let data = b"Hello, World!";

    let compressed = manager.compress(data).unwrap();
    let decompressed = manager.decompress(&compressed).unwrap();

    assert_eq!(decompressed, data);
}

#[test]
fn test_compress_decompress_large() {
    let manager = CompressionManager::new(test_config()).unwrap();
    let data = b"This is a longer test string that should compress well.  ". repeat(1000);

    let compressed = manager.compress(&data).unwrap();
    let decompressed = manager.decompress(&compressed).unwrap();

    assert_eq!(decompressed, data);
    assert!(compressed.len() < data.len());
}

#[test]
fn test_compression_disabled() {
    let mut config = test_config();
    config.enabled = false;

    let manager = CompressionManager::new(config).unwrap();
    let data = b"Test data". repeat(100);

    let result = manager.compress(&data).unwrap();
    
    // Should not be compressed
    assert! (!manager.is_compressed(&result));
}

#[test]
fn test_min_size_threshold() {
    let mut config = test_config();
    config.min_size = 1000;

    let manager = CompressionManager::new(config).unwrap();
    let small_data = b"Too small";

    let result = manager.compress(small_data).unwrap();
    
    // Should not be compressed (below threshold)
    assert!(!manager.is_compressed(&result));
}

#[test]
fn test_adaptive_compression() {
    let manager = CompressionManager::new(test_config()).unwrap();

    // Highly compressible data
    let compressible = vec![0x00u8; 10000];
    let result1 = manager.compress(&compressible).unwrap();
    assert!(manager.is_compressed(&result1));

    // Random-like data (incompressible)
    let incompressible:  Vec<u8> = (0..10000).map(|i| (i * 7 + 13) as u8).collect();
    let result2 = manager. compress(&incompressible).unwrap();
    
    // May or may not be compressed depending on ratio
    manager.decompress(&result2).unwrap();
}

#[test]
fn test_compression_levels() {
    let data = b"Test data for compression level testing.  ". repeat(100);

    let manager1 = CompressionManager::new(CompressionConfig {
        enabled:  true,
        level: 1,
        min_size: 0,
        adaptive: false,
    }).unwrap();

    let manager10 = CompressionManager::new(CompressionConfig {
        enabled: true,
        level:  10,
        min_size: 0,
        adaptive:  false,
    }).unwrap();

    let compressed1 = manager1.compress(&data).unwrap();
    let compressed10 = manager10.compress(&data).unwrap();

    // Higher level should compress better
    assert!(compressed10.len() <= compressed1.len());

    // Both should decompress correctly
    assert_eq!(manager1.decompress(&compressed1).unwrap(), data);
    assert_eq!(manager10.decompress(&compressed10).unwrap(), data);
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

    // Highly compressible (all zeros)
    let data = vec![0u8; 100000];
    let compressed = manager.compress(&data).unwrap();

    if let Some(ratio) = manager.compression_ratio(&compressed) {
        assert!(ratio > 10. 0); // Should compress very well
    }
}

#[test]
fn test_set_level() {
    let mut manager = CompressionManager::new(test_config()).unwrap();
    let data = b"Test data ". repeat(1000);

    manager.set_level(5).unwrap();

    let compressed = manager.compress(&data).unwrap();
    let decompressed = manager.decompress(&compressed).unwrap();

    assert_eq!(decompressed, data);
}

#[test]
fn test_zstd_compressor_direct() {
    let compressor = ZstdCompressor:: new(3).unwrap();
    let data = b"Direct compression test ". repeat(100);

    let compressed = compressor.compress(data).unwrap();
    let decompressed = compressor.decompress(&compressed, data.len()).unwrap();

    assert_eq!(decompressed, data);
}

#[test]
fn test_zstd_invalid_level() {
    assert!(ZstdCompressor::new(0).is_err());
    assert!(ZstdCompressor::new(23).is_err());
    assert!(ZstdCompressor:: new(-5).is_err());
}

#[test]
fn test_zstd_recommended_level() {
    assert_eq!(ZstdCompressor:: recommended_level(1024), 1);
    assert_eq!(ZstdCompressor:: recommended_level(10000), 3);
    assert_eq!(ZstdCompressor::recommended_level(100000), 5);
    assert_eq!(ZstdCompressor::recommended_level(10000000), 7);
}

#[test]
fn test_multiple_compress_decompress() {
    let manager = CompressionManager::new(test_config()).unwrap();

    for i in 0..100 {
        let data = format!("Test iteration {}", i).repeat(10);
        let compressed = manager. compress(data.as_bytes()).unwrap();
        let decompressed = manager.decompress(&compressed).unwrap();
        assert_eq!(decompressed, data. as_bytes());
    }
}

#[test]
fn test_binary_data_compression() {
    let manager = CompressionManager:: new(test_config()).unwrap();

    // Binary pattern
    let data:  Vec<u8> = (0..10000).map(|i| ((i / 256) % 256) as u8).collect();

    let compressed = manager.compress(&data).unwrap();
    let decompressed = manager.decompress(&compressed).unwrap();

    assert_eq!(decompressed, data);
}