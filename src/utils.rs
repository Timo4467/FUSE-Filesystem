//!  Utility functions for the deduplicating FUSE filesystem.
//! 
//! This module provides common utility functions used across the application,
//! including hashing, time conversion, and path manipulation.

use blake3::Hasher;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{DedupError, Result};

/// Compute BLAKE3 hash of data
///
/// BLAKE3 is used for content-addressable storage due to its speed
/// and cryptographic strength.
pub fn hash_data(data: &[u8]) -> [u8; 32] {
    let mut hasher = Hasher::new();
    hasher.update(data);
    *hasher.finalize().as_bytes()
}

/// Compute BLAKE3 hash and return as hex string
pub fn hash_data_hex(data: &[u8]) -> String {
    hex::encode(hash_data(data))
}

/// Verify data against expected hash
pub fn verify_hash(data: &[u8], expected_hash: &[u8; 32]) -> Result<()> {
    let actual_hash = hash_data(data);
    if &actual_hash != expected_hash {
        return Err(DedupError:: HashMismatch {
            expected: hex::encode(expected_hash),
            actual: hex::encode(actual_hash),
        });
    }
    Ok(())
}

/// Get current timestamp in seconds since UNIX epoch
pub fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("System time before UNIX epoch")
        .as_secs()
}

/// Get current timestamp in nanoseconds since UNIX epoch
pub fn current_timestamp_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("System time before UNIX epoch")
        .as_nanos()
}

/// Convert SystemTime to seconds and nanoseconds tuple
pub fn system_time_to_secs_nsecs(time: SystemTime) -> (i64, u32) {
    let duration = time
        .duration_since(UNIX_EPOCH)
        .expect("System time before UNIX epoch");
    (duration.as_secs() as i64, duration.subsec_nanos())
}

/// Convert seconds and nanoseconds to SystemTime
pub fn secs_nsecs_to_system_time(secs: i64, nsecs: u32) -> SystemTime {
    UNIX_EPOCH + std::time::Duration::new(secs as u64, nsecs)
}

/// Normalize path by removing .  and ..  components
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut components = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component:: ParentDir => {
                components.pop();
            }
            _ => components.push(component),
        }
    }
    components.iter().collect()
}

/// Split path into parent and filename
pub fn split_path(path:  &Path) -> Result<(&Path, &str)> {
    let parent = path.parent().ok_or_else(|| {
        DedupError::InvalidPath(format!("Path has no parent: {}", path.display()))
    })?;

    let filename = path.file_name().ok_or_else(|| {
        DedupError::InvalidPath(format!("Path has no filename: {}", path. display()))
    })?;

    let filename_str = filename.to_str().ok_or_else(|| {
        DedupError::InvalidPath(format!("Invalid UTF-8 in filename: {}", path.display()))
    })?;

    Ok((parent, filename_str))
}

/// Convert file mode to string representation (e.g., "rwxr-xr-x")
pub fn mode_to_string(mode: u32) -> String {
    let mut result = String::with_capacity(9);

    // Owner permissions
    result.push(if mode & 0o400 != 0 { 'r' } else { '-' });
    result.push(if mode & 0o200 != 0 { 'w' } else { '-' });
    result.push(if mode & 0o100 != 0 { 'x' } else { '-' });

    // Group permissions
    result. push(if mode & 0o040 != 0 { 'r' } else { '-' });
    result.push(if mode & 0o020 != 0 { 'w' } else { '-' });
    result.push(if mode & 0o010 != 0 { 'x' } else { '-' });

    // Other permissions
    result.push(if mode & 0o004 != 0 { 'r' } else { '-' });
    result.push(if mode & 0o002 != 0 { 'w' } else { '-' });
    result.push(if mode & 0o001 != 0 { 'x' } else { '-' });

    result
}

/// Format byte size in human-readable format
pub fn format_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB", "PB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;

    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }

    if unit_idx == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{:.2} {}", size, UNITS[unit_idx])
    }
}

/// Calculate deduplication ratio
///
/// Returns the ratio of logical size to physical size.
/// A ratio > 1.0 means data is deduplicated.
pub fn dedup_ratio(logical_size: u64, physical_size: u64) -> f64 {
    if physical_size == 0 {
        return 0.0;
    }
    logical_size as f64 / physical_size as f64
}

/// Round up to next multiple of alignment
pub fn align_up(value: usize, alignment: usize) -> usize {
    (value + alignment - 1) & !(alignment - 1)
}

/// Round down to previous multiple of alignment
pub fn align_down(value: usize, alignment: usize) -> usize {
    value & !(alignment - 1)
}

/// Generate a shard ID from hash
///
/// Used to distribute data across multiple shards for parallel access.
pub fn shard_id(hash: &[u8; 32], num_shards:  usize) -> usize {
    let id = u32::from_le_bytes([hash[0], hash[1], hash[2], hash[3]]);
    (id as usize) % num_shards
}

/// XOR two byte slices
///
/// Used for encryption and delta encoding.
pub fn xor_bytes(a: &[u8], b: &[u8], output: &mut [u8]) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), output.len());

    for i in 0..a.len() {
        output[i] = a[i] ^ b[i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_data() {
        let data = b"Hello, World!";
        let hash1 = hash_data(data);
        let hash2 = hash_data(data);
        assert_eq!(hash1, hash2);

        let different_data = b"Hello, Rust!";
        let hash3 = hash_data(different_data);
        assert_ne!(hash1, hash3);
    }

    #[test]
    fn test_verify_hash() {
        let data = b"Test data";
        let hash = hash_data(data);
        assert!(verify_hash(data, &hash).is_ok());

        let wrong_hash = [0u8; 32];
        assert!(verify_hash(data, &wrong_hash).is_err());
    }

    #[test]
    fn test_normalize_path() {
        let path = Path::new("/foo/./bar/../baz");
        let normalized = normalize_path(path);
        assert_eq!(normalized, PathBuf::from("/foo/baz"));
    }

    #[test]
    fn test_split_path() {
        let path = Path::new("/foo/bar/baz.txt");
        let (parent, filename) = split_path(path).unwrap();
        assert_eq!(parent, Path::new("/foo/bar"));
        assert_eq!(filename, "baz.txt");
    }

    #[test]
    fn test_mode_to_string() {
        assert_eq!(mode_to_string(0o755), "rwxr-xr-x");
        assert_eq!(mode_to_string(0o644), "rw-r--r--");
        assert_eq!(mode_to_string(0o000), "---------");
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1024), "1.00 KB");
        assert_eq!(format_size(1024 * 1024), "1.00 MB");
        assert_eq!(format_size(1536 * 1024), "1.50 MB");
    }

    #[test]
    fn test_dedup_ratio() {
        assert_eq!(dedup_ratio(1000, 500), 2.0);
        assert_eq!(dedup_ratio(1000, 1000), 1.0);
        assert_eq!(dedup_ratio(1000, 0), 0.0);
    }

    #[test]
    fn test_align() {
        assert_eq!(align_up(10, 4), 12);
        assert_eq!(align_up(12, 4), 12);
        assert_eq!(align_down(10, 4), 8);
        assert_eq!(align_down(12, 4), 12);
    }

    #[test]
    fn test_shard_id() {
        let hash = [0u8; 32];
        assert_eq!(shard_id(&hash, 256), 0);

        let mut hash2 = [0u8; 32];
        hash2[0] = 1;
        let shard = shard_id(&hash2, 256);
        assert!(shard < 256);
    }

    #[test]
    fn test_xor_bytes() {
        let a = [0b10101010, 0b11110000];
        let b = [0b11001100, 0b10101010];
        let mut output = [0u8; 2];
        xor_bytes(&a, &b, &mut output);
        assert_eq!(output, [0b01100110, 0b01011010]);
    }
}