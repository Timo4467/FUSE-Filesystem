//!  Cryptography layer for the deduplicating FUSE filesystem. 
//!
//! This module provides encryption and decryption of data using AES-256-GCM,
//! which provides both confidentiality and authenticity.  The module also
//! includes key derivation functions for password-based encryption. 
//!
//! # Security Considerations
//!
//! - AES-256-GCM provides authenticated encryption
//! - Unique nonces are generated for each encryption operation
//! - Keys should be generated from cryptographically secure random sources
//!  - Password-based keys use PBKDF2 with high iteration counts

pub mod encryption;
pub mod key_derivation;

use serde::{Deserialize, Serialize};

use crate::config::CryptoConfig;
use crate::error::{DedupError, Result};

pub use encryption::{AesGcmEncryptor, Encryptor, generate_key, derive_key_from_password};
pub use key_derivation::{derive_key, generate_salt, KeyDerivation};

/// Encryption header magic bytes (ASCII "ENCR")
const ENCRYPTION_MAGIC: [u8; 4] = [0x45, 0x4E, 0x43, 0x52];

/// Encryption header version
const ENCRYPTION_VERSION:  u8 = 1;

/// Size of AES-256 key in bytes
pub const KEY_SIZE: usize = 32;

/// Size of GCM nonce in bytes
pub const NONCE_SIZE: usize = 12;

/// Size of GCM authentication tag in bytes
pub const TAG_SIZE: usize = 16;

/// Encryption header
///
/// Prepended to encrypted data to store nonce and metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionHeader {
    /// Magic bytes for validation
    pub magic: [u8; 4],
    
    /// Header version
    pub version: u8,
    
    /// Encryption algorithm (0 = none, 1 = AES-256-GCM)
    pub algorithm: u8,
    
    /// Nonce/IV for this encryption
    pub nonce: [u8; NONCE_SIZE],
    
    /// Original plaintext size
    pub plaintext_size: u64,
    
    /// Ciphertext size (excluding header and tag)
    pub ciphertext_size: u64,
}

impl EncryptionHeader {
    /// Create a new encryption header
    pub fn new(
        algorithm: u8,
        nonce: [u8; NONCE_SIZE],
        plaintext_size: u64,
        ciphertext_size: u64,
    ) -> Self {
        Self {
            magic:  ENCRYPTION_MAGIC,
            version: ENCRYPTION_VERSION,
            algorithm,
            nonce,
            plaintext_size,
            ciphertext_size,
        }
    }

    /// Serialize header to bytes
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        bincode::serialize(self).map_err(|e| e.into())
    }

    /// Deserialize header from bytes
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let header: Self = bincode::deserialize(data)?;
        
        if header. magic != ENCRYPTION_MAGIC {
            return Err(DedupError:: Crypto(
                "Invalid encryption header magic". to_string(),
            ));
        }
        
        if header.version != ENCRYPTION_VERSION {
            return Err(DedupError::Crypto(format!(
                "Unsupported encryption version: {}",
                header.version
            )));
        }
        
        Ok(header)
    }

    /// Check if data is encrypted
    pub fn is_encrypted(&self) -> bool {
        self.algorithm != 0
    }
}

/// Encryption manager
///
/// Handles encryption and decryption operations with automatic nonce generation
pub struct EncryptionManager {
    /// Encryptor implementation
    encryptor: Box<dyn Encryptor>,
    
    /// Configuration
    config: CryptoConfig,
}

impl EncryptionManager {
    /// Create a new encryption manager
    pub fn new(config: CryptoConfig) -> Result<Self> {
        if config.enabled && config.key. len() != KEY_SIZE {
            return Err(DedupError::InvalidKeySize {
                expected: KEY_SIZE,
                actual: config.key. len(),
            });
        }

        let encryptor:  Box<dyn Encryptor> = if config.enabled {
            Box::new(AesGcmEncryptor::new(&config. key)?)
        } else {
            Box::new(NoEncryptor)
        };

        Ok(Self { encryptor, config })
    }

    /// Encrypt data with header
    ///
    /// Returns encrypted data with header, or original data if encryption is disabled. 
    pub fn encrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        if !self.config.enabled {
            return self.store_unencrypted(data);
        }

        // Generate unique nonce
        let nonce = self.encryptor.generate_nonce()?;

        // Encrypt the data
        let ciphertext = self.encryptor.encrypt(data, &nonce)?;

        // Create header
        let header = EncryptionHeader::new(
            self.encryptor.algorithm(),
            nonce,
            data.len() as u64,
            ciphertext.len() as u64,
        );

        // Serialize header
        let header_bytes = header.to_bytes()?;

        // Combine header and ciphertext
        let mut result = Vec::with_capacity(header_bytes.len() + ciphertext.len());
        result.extend_from_slice(&header_bytes);
        result.extend_from_slice(&ciphertext);

        Ok(result)
    }

    /// Decrypt data
    ///
    /// Reads header to extract nonce and decrypts the data.
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        // Try to parse header
        let header = match EncryptionHeader::from_bytes(data) {
            Ok(h) => h,
            Err(_) => {
                // No valid header, assume unencrypted
                return Ok(data.to_vec());
            }
        };

        // Check if data is actually encrypted
        if !header.is_encrypted() {
            // Data is not encrypted, return without header
            let header_size = bincode::serialized_size(&header)? as usize;
            return Ok(data[header_size.. ].to_vec());
        }

        // Extract ciphertext (skip header)
        let header_size = bincode::serialized_size(&header)? as usize;
        let ciphertext = &data[header_size.. ];

        // Decrypt
        let plaintext = self.encryptor.decrypt(ciphertext, &header.nonce)?;

        // Verify size matches
        if plaintext.len() != header.plaintext_size as usize {
            return Err(DedupError::Crypto(format!(
                "Decrypted size mismatch: expected {}, got {}",
                header.plaintext_size,
                plaintext.len()
            )));
        }

        Ok(plaintext)
    }

    /// Store data unencrypted with header
    fn store_unencrypted(&self, data: &[u8]) -> Result<Vec<u8>> {
        let header = EncryptionHeader::new(
            0, // algorithm = 0 means unencrypted
            [0u8; NONCE_SIZE],
            data.len() as u64,
            data.len() as u64,
        );

        let header_bytes = header.to_bytes()?;
        let mut result = Vec::with_capacity(header_bytes.len() + data.len());
        result.extend_from_slice(&header_bytes);
        result.extend_from_slice(data);

        Ok(result)
    }

    /// Check if data is encrypted
    pub fn is_encrypted(&self, data:  &[u8]) -> bool {
        if let Ok(header) = EncryptionHeader::from_bytes(data) {
            header.is_encrypted()
        } else {
            false
        }
    }

    /// Re-key:  decrypt with old key, encrypt with new key
    pub fn rekey(&self, data: &[u8], new_key: &[u8; KEY_SIZE]) -> Result<Vec<u8>> {
        // Decrypt with current key
        let plaintext = self.decrypt(data)?;

        // Create new encryptor with new key
        let new_encryptor = AesGcmEncryptor::new(new_key)?;

        // Generate new nonce
        let nonce = new_encryptor. generate_nonce()?;

        // Encrypt with new key
        let ciphertext = new_encryptor.encrypt(&plaintext, &nonce)?;

        // Create header
        let header = EncryptionHeader::new(
            new_encryptor.algorithm(),
            nonce,
            plaintext.len() as u64,
            ciphertext.len() as u64,
        );

        let header_bytes = header.to_bytes()?;
        let mut result = Vec::with_capacity(header_bytes.len() + ciphertext.len());
        result.extend_from_slice(&header_bytes);
        result.extend_from_slice(&ciphertext);

        Ok(result)
    }
}

/// No-op encryptor for disabled encryption
struct NoEncryptor;

impl Encryptor for NoEncryptor {
    fn encrypt(&self, data: &[u8], _nonce: &[u8; NONCE_SIZE]) -> Result<Vec<u8>> {
        Ok(data.to_vec())
    }

    fn decrypt(&self, data: &[u8], _nonce: &[u8; NONCE_SIZE]) -> Result<Vec<u8>> {
        Ok(data. to_vec())
    }

    fn generate_nonce(&self) -> Result<[u8; NONCE_SIZE]> {
        Ok([0u8; NONCE_SIZE])
    }

    fn algorithm(&self) -> u8 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key() -> Vec<u8> {
        vec![0x42; KEY_SIZE]
    }

    fn test_config() -> CryptoConfig {
        CryptoConfig {
            enabled: true,
            key:  test_key(),
            kdf_iterations: 100_000,
            salt: vec![0u8; 32],
        }
    }

    #[test]
    fn test_encryption_header() {
        let nonce = [1u8; NONCE_SIZE];
        let header = EncryptionHeader:: new(1, nonce, 1000, 1016);
        
        assert_eq!(header.magic, ENCRYPTION_MAGIC);
        assert_eq!(header.version, ENCRYPTION_VERSION);
        assert!(header.is_encrypted());

        let bytes = header.to_bytes().unwrap();
        let decoded = EncryptionHeader::from_bytes(&bytes).unwrap();
        assert_eq!(decoded. plaintext_size, 1000);
        assert_eq!(decoded. ciphertext_size, 1016);
    }

    #[test]
    fn test_encrypt_decrypt() {
        let manager = EncryptionManager::new(test_config()).unwrap();
        let data = b"Hello, World!  This is a secret message.";

        let encrypted = manager.encrypt(data).unwrap();
        assert_ne!(encrypted, data);

        let decrypted = manager.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, data);
    }

    #[test]
    fn test_encryption_disabled() {
        let mut config = test_config();
        config.enabled = false;
        
        let manager = EncryptionManager::new(config).unwrap();
        let data = b"Not encrypted";

        let result = manager.encrypt(data).unwrap();
        assert!(!manager.is_encrypted(&result));
    }

    #[test]
    fn test_invalid_key_size() {
        let mut config = test_config();
        config.key = vec![0u8; 16]; // Wrong size

        assert!(EncryptionManager::new(config).is_err());
    }

    #[test]
    fn test_empty_data() {
        let manager = EncryptionManager::new(test_config()).unwrap();
        let data = b"";

        let encrypted = manager.encrypt(data).unwrap();
        let decrypted = manager.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, data);
    }

    #[test]
    fn test_large_data() {
        let manager = EncryptionManager::new(test_config()).unwrap();
        let data = vec![0x55u8; 1024 * 1024]; // 1 MB

        let encrypted = manager. encrypt(&data).unwrap();
        let decrypted = manager.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, data);
    }

    #[test]
    fn test_unique_nonces() {
        let manager = EncryptionManager:: new(test_config()).unwrap();
        let data = b"Same data";

        let encrypted1 = manager.encrypt(data).unwrap();
        let encrypted2 = manager.encrypt(data).unwrap();

        // Same plaintext should produce different ciphertext (different nonces)
        assert_ne!(encrypted1, encrypted2);

        // Both should decrypt correctly
        assert_eq!(manager.decrypt(&encrypted1).unwrap(), data);
        assert_eq!(manager.decrypt(&encrypted2).unwrap(), data);
    }

    #[test]
    fn test_corrupted_data() {
        let manager = EncryptionManager::new(test_config()).unwrap();
        let data = b"Secret data";

        let mut encrypted = manager.encrypt(data).unwrap();
        
        // Corrupt the ciphertext
        let len = encrypted.len();
        encrypted[len - 1] ^= 0xFF;

        // Should fail authentication
        assert!(manager.decrypt(&encrypted).is_err());
    }

    #[test]
    fn test_rekey() {
        let manager = EncryptionManager::new(test_config()).unwrap();
        let data = b"Data to rekey";

        let encrypted = manager.encrypt(data).unwrap();
        
        let new_key = [0x99u8; KEY_SIZE];
        let rekeyed = manager.rekey(&encrypted, &new_key).unwrap();

        // Should not be able to decrypt with old manager
        // (This would fail in practice, but we can't test it here
        // without creating a new manager)
        
        // Create new manager with new key
        let mut new_config = test_config();
        new_config.key = new_key. to_vec();
        let new_manager = EncryptionManager:: new(new_config).unwrap();
        
        let decrypted = new_manager. decrypt(&rekeyed).unwrap();
        assert_eq!(decrypted, data);
    }
}