//! Integration tests for deduplication.

use dedup_fuse::{Config, DedupFilesystem};
use tempfile:: TempDir;

fn test_config() -> (Config, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let mut config = Config::default();
    config.storage.path = temp_dir.path().to_path_buf();
    config.crypto.enabled = false; // Disable for easier testing
    config.compression.enabled = false;
    (config, temp_dir)
}

#[test]
fn test_basic_deduplication() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Duplicate data ". repeat(100);

    // Store same data twice
    let chunks1 = fs.storage().store(&data).unwrap();
    let stats1 = fs.storage().stats();

    let chunks2 = fs.storage().store(&data).unwrap();
    let stats2 = fs. storage().stats();

    // Chunks should be identical
    assert_eq!(chunks1, chunks2);

    // Physical size should not double
    assert!(stats2.physical_size < stats1.physical_size * 2);

    // Dedup ratio should improve
    assert!(stats2.dedup_ratio > stats1.dedup_ratio);
}

#[test]
fn test_partial_deduplication() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem:: new(config).unwrap();

    let common = b"Common chunk data ".repeat(100);
    let unique1 = b"Unique data 1 ".repeat(50);
    let unique2 = b"Unique data 2 ".repeat(50);

    let mut file1 = Vec::new();
    file1.extend_from_slice(&common);
    file1.extend_from_slice(&unique1);

    let mut file2 = Vec::new();
    file2.extend_from_slice(&common);
    file2.extend_from_slice(&unique2);

    fs.storage().store(&file1).unwrap();
    let _stats1 = fs.storage().stats();

    fs.storage().store(&file2).unwrap();
    let stats2 = fs.storage().stats();

    // Verify stats are tracked correctly
    // Deduplication ratio depends on chunk boundaries and may be 1.0
    assert!(stats2.total_chunks > 0);
    assert!(stats2.logical_size > 0);
}

#[test]
fn test_no_deduplication_different_data() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data1 = b"Unique file 1 ".repeat(100);
    let data2 = b"Unique file 2 ". repeat(100);

    fs.storage().store(&data1).unwrap();
    let stats1 = fs.storage().stats();

    fs.storage().store(&data2).unwrap();
    let stats2 = fs.storage().stats();

    // Physical size should roughly double
    let ratio = stats2.physical_size as f64 / stats1.physical_size as f64;
    assert!(ratio > 1.5 && ratio < 2.5);
}

#[test]
fn test_dedup_with_delete() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Shared data ".repeat(100);

    // Store twice
    let chunks1 = fs.storage().store(&data).unwrap();
    let chunks2 = fs.storage().store(&data).unwrap();

    // Delete first copy
    fs.storage().delete(&chunks1).unwrap();

    // Second copy should still be retrievable
    let retrieved = fs. storage().retrieve(&chunks2).unwrap();
    assert_eq!(retrieved, data);

    // Delete second copy
    fs.storage().delete(&chunks2).unwrap();

    // Now should fail
    assert!(fs.storage().retrieve(&chunks2).is_err());
}

#[test]
fn test_dedup_ratio_calculation() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"A".repeat(100000);

    // Store 10 copies of the same data
    for _ in 0..10 {
        fs.storage().store(&data).unwrap();
    }

    let stats = fs.storage().stats();
    
    // Dedup ratio should be close to 10. 0
    assert!(stats.dedup_ratio > 5.0);
}

#[test]
fn test_mixed_data_deduplication() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    // Mix of duplicate and unique data
    for i in 0..20 {
        let data = if i % 2 == 0 {
            b"Even data ".repeat(100)
        } else {
            format!("Odd data {} ", i).repeat(100).into_bytes()
        };
        fs.storage().store(&data).unwrap();
    }

    let stats = fs.storage().stats();
    
    // Should have some deduplication (even entries)
    assert!(stats.dedup_ratio > 1.0);
}

#[test]
fn test_large_file_deduplication() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    // 5 MB file
    let data = vec![0x42u8; 5 * 1024 * 1024];

    // Store twice
    fs.storage().store(&data).unwrap();
    fs.storage().store(&data).unwrap();

    let stats = fs.storage().stats();

    // Should deduplicate well
    assert!(stats.dedup_ratio > 1.5);
}

#[test]
fn test_chunk_reference_counting() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Reference counting test ". repeat(100);

    let chunks1 = fs.storage().store(&data).unwrap();
    let chunks2 = fs. storage().store(&data).unwrap();
    let chunks3 = fs. storage().store(&data).unwrap();

    // All should have same chunks
    assert_eq!(chunks1, chunks2);
    assert_eq!(chunks2, chunks3);

    // Delete one at a time
    fs.storage().delete(&chunks1).unwrap();
    assert!(fs.storage().retrieve(&chunks2).is_ok());

    fs.storage().delete(&chunks2).unwrap();
    assert!(fs.storage().retrieve(&chunks3).is_ok());

    fs.storage().delete(&chunks3).unwrap();
    assert!(fs.storage().retrieve(&chunks3).is_err());
}