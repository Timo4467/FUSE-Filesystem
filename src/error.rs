//! Error types for the deduplicating FUSE filesystem. 
//!
//! This module defines all error types used throughout the application,
//! providing detailed error information for debugging and user feedback.

use std::io;
use thiserror::Error;

/// Main error type for the deduplicating filesystem
#[derive(Error, Debug)]
pub enum DedupError {
    /// I/O errors from the underlying storage
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    /// Serialization/deserialization errors
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),

    /// Encryption/decryption errors
    #[error("Cryptography error: {0}")]
    Crypto(String),

    /// Compression/decompression errors
    #[error("Compression error: {0}")]
    Compression(String),

    /// Filesystem-specific errors
    #[error("Filesystem error: {0}")]
    Filesystem(String),

    /// Inode not found
    #[error("Inode {0} not found")]
    InodeNotFound(u64),

    /// Invalid path
    #[error("Invalid path: {0}")]
    InvalidPath(String),

    /// Permission denied
    #[error("Permission denied:  {0}")]
    PermissionDenied(String),

    /// File already exists
    #[error("File already exists: {0}")]
    FileExists(String),

    /// Directory not empty
    #[error("Directory not empty: {0}")]
    DirectoryNotEmpty(String),

    /// Not a directory
    #[error("Not a directory: {0}")]
    NotADirectory(String),

    /// Is a directory
    #[error("Is a directory: {0}")]
    IsADirectory(String),

    /// Storage backend error
    #[error("Storage error: {0}")]
    Storage(String),

    /// Index error
    #[error("Index error: {0}")]
    Index(String),

    /// Snapshot error
    #[error("Snapshot error: {0}")]
    Snapshot(String),

    /// Invalid configuration
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    /// Hash mismatch (data corruption)
    #[error("Hash mismatch: expected {expected}, got {actual}")]
    HashMismatch { expected: String, actual: String },

    /// Not enough space
    #[error("Not enough space: requested {requested}, available {available}")]
    NotEnoughSpace { requested: u64, available: u64 },

    /// Invalid key size
    #[error("Invalid key size: expected {expected} bytes, got {actual} bytes")]
    InvalidKeySize { expected: usize, actual:  usize },

    /// Unsupported operation
    #[error("Unsupported operation:  {0}")]
    Unsupported(String),

    /// Lock error (poisoned lock)
    #[error("Lock error: {0}")]
    Lock(String),

    /// Generic error
    #[error("{0}")]
    Other(String),
}

/// Result type alias for deduplicating filesystem operations
pub type Result<T> = std::result::Result<T, DedupError>;

impl DedupError {
    /// Convert error to POSIX errno
    ///
    /// Maps internal errors to appropriate POSIX error codes for FUSE operations.
    pub fn to_errno(&self) -> i32 {
        match self {
            DedupError::Io(e) => match e. raw_os_error() {
                Some(errno) => errno,
                None => libc::EIO,
            },
            DedupError::InodeNotFound(_) => libc::ENOENT,
            DedupError::InvalidPath(_) => libc::EINVAL,
            DedupError::PermissionDenied(_) => libc::EACCES,
            DedupError::FileExists(_) => libc::EEXIST,
            DedupError:: DirectoryNotEmpty(_) => libc::ENOTEMPTY,
            DedupError::NotADirectory(_) => libc::ENOTDIR,
            DedupError::IsADirectory(_) => libc::EISDIR,
            DedupError::NotEnoughSpace { .. } => libc::ENOSPC,
            DedupError:: Unsupported(_) => libc::ENOSYS,
            DedupError:: HashMismatch { .. } => libc::EIO,
            DedupError:: Crypto(_) => libc::EIO,
            DedupError::Compression(_) => libc::EIO,
            DedupError::Storage(_) => libc::EIO,
            DedupError:: Index(_) => libc::EIO,
            DedupError::Snapshot(_) => libc::EIO,
            DedupError::Lock(_) => libc::EAGAIN,
            _ => libc::EIO,
        }
    }

    /// Check if error is recoverable
    pub fn is_recoverable(&self) -> bool {
        matches!(
            self,
            DedupError::Lock(_) | DedupError::NotEnoughSpace { .. }
        )
    }

    /// Check if error indicates data corruption
    pub fn is_corruption(&self) -> bool {
        matches!(self, DedupError::HashMismatch { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_to_errno() {
        assert_eq!(DedupError:: InodeNotFound(1).to_errno(), libc::ENOENT);
        assert_eq!(
            DedupError:: PermissionDenied("test". to_string()).to_errno(),
            libc::EACCES
        );
        assert_eq!(
            DedupError::FileExists("test".to_string()).to_errno(),
            libc::EEXIST
        );
    }

    #[test]
    fn test_is_recoverable() {
        assert!(DedupError::Lock("test".to_string()).is_recoverable());
        assert!(DedupError::NotEnoughSpace {
            requested: 100,
            available: 50
        }
        .is_recoverable());
        assert! (!DedupError::HashMismatch {
            expected:  "abc".to_string(),
            actual: "def".to_string()
        }
        .is_recoverable());
    }

    #[test]
    fn test_is_corruption() {
        assert!(DedupError:: HashMismatch {
            expected: "abc".to_string(),
            actual: "def".to_string()
        }
        .is_corruption());
        assert!(!DedupError::InodeNotFound(1).is_corruption());
    }
}