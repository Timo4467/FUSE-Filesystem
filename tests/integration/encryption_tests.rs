//! Integration tests for encryption. 

use dedup_fuse::{Config, DedupFilesystem};
use dedup_fuse::crypto::{generate_key, derive_key_from_password};
use tempfile::TempDir;

fn test_config_with_key(key: Vec<u8>) -> (Config, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let mut config = Config::default();
    config.storage.path = temp_dir.path().to_path_buf();
    config.crypto.enabled = true;
    config.crypto.key = key;
    config.compression.enabled = false; // Test encryption only
    (config, temp_dir)
}

#[test]
fn test_encrypted_storage() {
    let key = generate_key().to_vec();
    let (config, _temp) = test_config_with_key(key);
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Secret data that needs encryption";
    
    let chunks = fs.storage().store(data).unwrap();
    let retrieved = fs.storage().retrieve(&chunks).unwrap();

    assert_eq!(retrieved, data);
}

#[test]
fn test_large_encrypted_file() {
    let key = generate_key().to_vec();
    let (config, _temp) = test_config_with_key(key);
    let fs = DedupFilesystem::new(config).unwrap();

    // 2 MB encrypted file
    let data = vec![0x99u8; 2 * 1024 * 1024];
    
    let chunks = fs. storage().store(&data).unwrap();
    let retrieved = fs. storage().retrieve(&chunks).unwrap();

    assert_eq!(retrieved, data);
}

#[test]
fn test_wrong_key_fails() {
    let key1 = generate_key().to_vec();
    let (config1, temp) = test_config_with_key(key1);
    let fs1 = DedupFilesystem::new(config1).unwrap();

    let data = b"Secret message";
    let chunks = fs1.storage().store(data).unwrap();

    // Try to read with different key
    let key2 = generate_key().to_vec();
    let mut config2 = Config::default();
    config2.storage.path = temp.path().to_path_buf();
    config2.crypto.enabled = true;
    config2.crypto.key = key2;

    let fs2 = DedupFilesystem::new(config2).unwrap();
    
    // Should fail to decrypt
    let result = fs2.storage().retrieve(&chunks);
    assert!(result.is_err());
}

#[test]
fn test_password_derived_key() {
    use dedup_fuse::crypto::generate_salt;

    let password = "MySecurePassword123!";
    let salt = generate_salt();
    
    let key = derive_key_from_password(password, &salt, 10_000).unwrap();
    
    let (config, _temp) = test_config_with_key(key. to_vec());
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Password protected data";
    let chunks = fs.storage().store(data).unwrap();
    let retrieved = fs.storage().retrieve(&chunks).unwrap();

    assert_eq!(retrieved, data);
}

#[test]
fn test_encryption_with_deduplication() {
    let key = generate_key().to_vec();
    let (config, _temp) = test_config_with_key(key);
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Encrypted duplicate ". repeat(100);

    // Store twice
    let chunks1 = fs.storage().store(&data).unwrap();
    let chunks2 = fs.storage().store(&data).unwrap();

    // Should NOT deduplicate (different nonces)
    // Actually, our implementation stores encrypted chunks, so they will differ
    // Let's verify both decrypt correctly
    let retrieved1 = fs.storage().retrieve(&chunks1).unwrap();
    let retrieved2 = fs.storage().retrieve(&chunks2).unwrap();

    assert_eq!(retrieved1, data);
    assert_eq!(retrieved2, data);
}

#[test]
fn test_encryption_empty_file() {
    let key = generate_key().to_vec();
    let (config, _temp) = test_config_with_key(key);
    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"";
    let chunks = fs.storage().store(data).unwrap();
    let retrieved = fs.storage().retrieve(&chunks).unwrap();

    assert_eq!(retrieved, data);
}

#[test]
fn test_encryption_binary_data() {
    let key = generate_key().to_vec();
    let (config, _temp) = test_config_with_key(key);
    let fs = DedupFilesystem::new(config).unwrap();

    // All possible byte values
    let data: Vec<u8> = (0..=255).cycle().take(10000).collect();
    
    let chunks = fs. storage().store(&data).unwrap();
    let retrieved = fs. storage().retrieve(&chunks).unwrap();

    assert_eq!(retrieved, data);
}

#[test]
fn test_multiple_encrypted_files() {
    let key = generate_key().to_vec();
    let (config, _temp) = test_config_with_key(key);
    let fs = DedupFilesystem::new(config).unwrap();

    let files = vec![
        b"Secret file 1".to_vec(),
        b"Secret file 2". to_vec(),
        b"Secret file 3".to_vec(),
    ];

    let mut all_chunks = Vec::new();
    for file in &files {
        all_chunks.push(fs.storage().store(file).unwrap());
    }

    for (i, chunks) in all_chunks.iter().enumerate() {
        let retrieved = fs.storage().retrieve(chunks).unwrap();
        assert_eq!(retrieved, files[i]);
    }
}

#[test]
fn test_encryption_disabled() {
    let temp_dir = TempDir::new().unwrap();
    let mut config = Config::default();
    config.storage.path = temp_dir.path().to_path_buf();
    config.crypto. enabled = false;

    let fs = DedupFilesystem::new(config).unwrap();

    let data = b"Unencrypted data";
    let chunks = fs.storage().store(data).unwrap();
    let retrieved = fs.storage().retrieve(&chunks).unwrap();

    assert_eq!(retrieved, data);
}