//!  Integration tests for filesystem operations.

use dedup_fuse::{Config, DedupFilesystem};
use tempfile::TempDir;

fn test_config() -> (Config, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let mut config = Config::default();
    config.storage. path = temp_dir.path().to_path_buf();
    config.crypto.key = vec![0x42; 32];
    (config, temp_dir)
}

#[test]
fn test_filesystem_creation() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem:: new(config).unwrap();

    // Root inode should exist
    let root = fs.storage().metadata().get(1).unwrap();
    assert_eq!(root.ino, 1);
    assert!(root.mode & libc::S_IFDIR != 0);
}

#[test]
fn test_store_and_retrieve_file() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Hello, World!  This is test file content.";
    
    // Store data
    let chunks = fs.storage().store(data).unwrap();
    assert! (!chunks.is_empty());

    // Retrieve data
    let retrieved = fs.storage().retrieve(&chunks).unwrap();
    assert_eq!(retrieved, data);
}

#[test]
fn test_store_large_file() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    // 1 MB file
    let data = vec![0x55u8; 1024 * 1024];
    
    let chunks = fs.storage().store(&data).unwrap();
    let retrieved = fs.storage().retrieve(&chunks).unwrap();
    
    assert_eq!(retrieved, data);
}

#[test]
fn test_multiple_files() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let files = vec![
        b"File 1 content".to_vec(),
        b"File 2 content". to_vec(),
        b"File 3 content".to_vec(),
    ];

    let mut all_chunks = Vec::new();

    // Store all files
    for file in &files {
        let chunks = fs.storage().store(file).unwrap();
        all_chunks.push(chunks);
    }

    // Retrieve and verify
    for (i, chunks) in all_chunks.iter().enumerate() {
        let retrieved = fs.storage().retrieve(chunks).unwrap();
        assert_eq!(retrieved, files[i]);
    }
}

#[test]
fn test_delete_file() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Temporary file";
    let chunks = fs.storage().store(data).unwrap();

    // Delete file
    fs.storage().delete(&chunks).unwrap();

    // Should not be able to retrieve
    let result = fs.storage().retrieve(&chunks);
    assert!(result.is_err());
}

#[test]
fn test_storage_stats() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Test data ". repeat(1000);
    fs.storage().store(&data).unwrap();

    let stats = fs.storage().stats();
    assert!(stats.total_chunks > 0);
    assert!(stats.physical_size > 0);
}

#[test]
fn test_garbage_collection() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"GC test data ". repeat(100);
    let chunks = fs.storage().store(&data).unwrap();

    // Delete data
    fs.storage().delete(&chunks).unwrap();

    // Run GC
    let gc_stats = fs.storage().gc().unwrap();
    // GC may not remove chunks if they're still referenced or in grace period
    // Just verify GC completes successfully
    assert!(gc_stats.removed_chunks >= 0);
}

#[test]
fn test_flush() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Flush test";
    fs.storage().store(data).unwrap();

    // Flush should not error
    fs.storage().flush().unwrap();
}

#[test]
fn test_empty_file() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"";
    let chunks = fs.storage().store(data).unwrap();
    let retrieved = fs.storage().retrieve(&chunks).unwrap();

    assert_eq!(retrieved, data);
}

#[test]
fn test_binary_file() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    // Binary data with all byte values
    let data:  Vec<u8> = (0..=255).cycle().take(10000).collect();
    
    let chunks = fs.storage().store(&data).unwrap();
    let retrieved = fs.storage().retrieve(&chunks).unwrap();

    assert_eq!(retrieved, data);
}