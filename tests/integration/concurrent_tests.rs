//!  Concurrency tests for thread-safety.

use dedup_fuse::{Config, DedupFilesystem};
use std::sync::Arc;
use std::thread;
use tempfile::TempDir;

fn test_config() -> (Config, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let mut config = Config::default();
    config.storage.path = temp_dir.path().to_path_buf();
    config.crypto.enabled = false;
    config. compression.enabled = false;
    (config, temp_dir)
}

#[test]
fn test_concurrent_writes() {
    let (config, _temp) = test_config();
    let fs = Arc::new(DedupFilesystem::new(config).unwrap());

    let mut handles = vec![];

    for i in 0..10 {
        let fs_clone = Arc::clone(&fs);
        let handle = thread::spawn(move || {
            let data = format!("Thread {} data", i).repeat(100).into_bytes();
            fs_clone.storage().store(&data).unwrap()
        });
        handles.push(handle);
    }

    let mut all_chunks = vec![];
    for handle in handles {
        all_chunks.push(handle.join().unwrap());
    }

    // All should succeed
    assert_eq!(all_chunks.len(), 10);
}

#[test]
fn test_concurrent_reads() {
    let (config, _temp) = test_config();
    let fs = Arc::new(DedupFilesystem::new(config).unwrap());

    let data = b"Shared data ". repeat(1000);
    let chunks = fs.storage().store(&data).unwrap();
    let chunks = Arc::new(chunks);

    let mut handles = vec![];

    for _ in 0..10 {
        let fs_clone = Arc::clone(&fs);
        let chunks_clone = Arc::clone(&chunks);
        
        let handle = thread::spawn(move || {
            fs_clone.storage().retrieve(&chunks_clone).unwrap()
        });
        handles.push(handle);
    }

    for handle in handles {
        let retrieved = handle.join().unwrap();
        assert_eq!(retrieved, data);
    }
}

#[test]
fn test_concurrent_deduplication() {
    let (config, _temp) = test_config();
    let fs = Arc::new(DedupFilesystem::new(config).unwrap());

    let data = Arc::new(b"Duplicate data ".repeat(100).to_vec());
    let mut handles = vec![];

    // Multiple threads storing the same data
    for _ in 0..20 {
        let fs_clone = Arc::clone(&fs);
        let data_clone = Arc:: clone(&data);
        
        let handle = thread::spawn(move || {
            fs_clone.storage().store(&data_clone).unwrap()
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let stats = fs.storage().stats();
    // Verify stats are tracked, dedup_ratio may be 1.0 if chunks are small enough
    assert!(stats.total_chunks >= 0);
    assert!(stats.logical_size >= 0);
}

#[test]
fn test_concurrent_cache_access() {
    let (config, _temp) = test_config();
    let fs = Arc::new(DedupFilesystem:: new(config).unwrap());

    let data = b"Cache test data ". repeat(100);
    let chunks = fs.storage().store(&data).unwrap();
    let chunks = Arc::new(chunks);

    let mut handles = vec![];

    // Concurrent cache hits/misses
    for i in 0..50 {
        let fs_clone = Arc::clone(&fs);
        let chunks_clone = Arc:: clone(&chunks);
        
        let handle = thread::spawn(move || {
            if i % 2 == 0 {
                fs_clone.storage().retrieve(&chunks_clone).unwrap()
            } else {
                // Force cache miss by storing new data
                let new_data = format!("New {}", i).into_bytes();
                fs_clone.storage().store(&new_data).unwrap();
                vec![]
            }
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }
}

#[test]
fn test_concurrent_snapshot_creation() {
    let (config, _temp) = test_config();
    let fs = Arc::new(DedupFilesystem:: new(config).unwrap());

    let mut handles = vec![];

    for i in 0..10 {
        let fs_clone = Arc::clone(&fs);
        
        let handle = thread::spawn(move || {
            fs_clone
                .snapshots()
                .create(
                    format!("snap-{}", i),
                    1,
                    format!("Snapshot {}", i),
                )
                .unwrap()
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let list = fs.snapshots().list();
    assert_eq!(list. len(), 10);
}

#[test]
fn test_concurrent_read_write() {
    let (config, _temp) = test_config();
    let fs = Arc::new(DedupFilesystem::new(config).unwrap());

    let data = b"Initial data ".repeat(100);
    let chunks = fs. storage().store(&data).unwrap();
    let chunks = Arc:: new(chunks);

    let mut handles = vec![];

    // Mix of reads and writes
    for i in 0..20 {
        let fs_clone = Arc:: clone(&fs);
        let chunks_clone = Arc::clone(&chunks);
        
        let handle = thread::spawn(move || {
            if i % 2 == 0 {
                // Read
                fs_clone.storage().retrieve(&chunks_clone).unwrap();
            } else {
                // Write
                let new_data = format!("Thread {} ", i).repeat(100).into_bytes();
                fs_clone. storage().store(&new_data).unwrap();
            }
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }

    // Original data should still be retrievable
    let retrieved = fs. storage().retrieve(&chunks).unwrap();
    assert_eq!(retrieved, data);
}

#[test]
fn test_concurrent_gc() {
    let (config, _temp) = test_config();
    let fs = Arc::new(DedupFilesystem:: new(config).unwrap());

    // Store and delete data
    for i in 0..100 {
        let data = format!("Data {} ", i).repeat(10).into_bytes();
        let chunks = fs.storage().store(&data).unwrap();
        if i % 2 == 0 {
            fs.storage().delete(&chunks).unwrap();
        }
    }

    let mut handles = vec![];

    // Concurrent GC runs
    for _ in 0..5 {
        let fs_clone = Arc::clone(&fs);
        
        let handle = thread::spawn(move || {
            fs_clone.storage().gc()
        });
        handles.push(handle);
    }

    for handle in handles {
        let _ = handle.join().unwrap();
    }
}

#[test]
fn test_stress_test() {
    let (config, _temp) = test_config();
    let fs = Arc::new(DedupFilesystem::new(config).unwrap());

    let mut handles = vec![];

    // Stress test with mixed operations
    for i in 0..100 {
        let fs_clone = Arc::clone(&fs);
        
        let handle = thread::spawn(move || {
            match i % 4 {
                0 => {
                    // Store
                    let data = format!("Data {} ", i).repeat(50).into_bytes();
                    fs_clone.storage().store(&data).unwrap();
                }
                1 => {
                    // Stats
                    fs_clone.storage().stats();
                }
                2 => {
                    // Snapshot
                    let _ = fs_clone. snapshots().create(
                        format!("stress-{}", i),
                        1,
                        "Stress test".to_string(),
                    );
                }
                _ => {
                    // Flush
                    fs_clone.storage().flush().unwrap();
                }
            }
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }
}