//! AES-256-GCM encryption implementation.
//!
//!  Provides authenticated encryption using AES-256 in GCM mode. 
//! GCM (Galois/Counter Mode) provides both confidentiality and authenticity. 

use aes_gcm::{aead::rand_core::RngCore, Aes256Gcm, Nonce};
use aes_gcm::aead::{Aead, AeadInPlace, KeyInit, OsRng};

use crate::crypto::{KEY_SIZE, NONCE_SIZE};
use crate::error::{DedupError, Result};

/// Encryption trait
///
/// Defines the interface for encryption algorithms
pub trait Encryptor: Send + Sync {
    /// Encrypt data with given nonce
    fn encrypt(&self, data: &[u8], nonce: &[u8; NONCE_SIZE]) -> Result<Vec<u8>>;
    
    /// Decrypt data with given nonce
    fn decrypt(&self, data: &[u8], nonce: &[u8; NONCE_SIZE]) -> Result<Vec<u8>>;
    
    /// Generate a random nonce
    fn generate_nonce(&self) -> Result<[u8; NONCE_SIZE]>;
    
    /// Get algorithm identifier
    fn algorithm(&self) -> u8;
}

/// AES-256-GCM encryptor
///
/// Provides authenticated encryption with AES-256 in GCM mode
pub struct AesGcmEncryptor {
    cipher: Aes256Gcm,
}

impl AesGcmEncryptor {
    /// Create a new AES-GCM encryptor
    ///
    /// # Arguments
    ///
    /// * `key` - 32-byte encryption key
    pub fn new(key: &[u8]) -> Result<Self> {
        if key.len() != KEY_SIZE {
            return Err(DedupError::InvalidKeySize {
                expected: KEY_SIZE,
                actual: key.len(),
            });
        }

        let key_array:  [u8; KEY_SIZE] = key.try_into().map_err(|_| {
            DedupError:: Crypto("Failed to convert key to array".to_string())
        })?;

        let cipher = Aes256Gcm::new(&key_array. into());

        Ok(Self { cipher })
    }

    /// Encrypt data in place (for zero-copy operations)
    pub fn encrypt_in_place(
        &self,
        nonce: &[u8; NONCE_SIZE],
        associated_data: &[u8],
        buffer: &mut Vec<u8>,
    ) -> Result<()> {
        let nonce = Nonce::from_slice(nonce);
        
        self.cipher
            .encrypt_in_place(nonce, associated_data, buffer)
            .map_err(|e| DedupError::Crypto(format!("Encryption failed: {}", e)))
    }

    /// Decrypt data in place (for zero-copy operations)
    pub fn decrypt_in_place(
        &self,
        nonce: &[u8; NONCE_SIZE],
        associated_data: &[u8],
        buffer: &mut Vec<u8>,
    ) -> Result<()> {
        let nonce = Nonce::from_slice(nonce);
        
        self.cipher
            .decrypt_in_place(nonce, associated_data, buffer)
            .map_err(|e| DedupError:: Crypto(format!("Decryption failed: {}", e)))
    }
}

impl Encryptor for AesGcmEncryptor {
    fn encrypt(&self, data: &[u8], nonce: &[u8; NONCE_SIZE]) -> Result<Vec<u8>> {
        let nonce = Nonce::from_slice(nonce);
        
        self.cipher
            .encrypt(nonce, data)
            .map_err(|e| DedupError::Crypto(format!("Encryption failed: {}", e)))
    }

    fn decrypt(&self, data: &[u8], nonce: &[u8; NONCE_SIZE]) -> Result<Vec<u8>> {
        let nonce = Nonce::from_slice(nonce);
        
        self.cipher
            .decrypt(nonce, data)
            .map_err(|e| DedupError::Crypto(format! ("Decryption failed: {}", e)))
    }

    fn generate_nonce(&self) -> Result<[u8; NONCE_SIZE]> {
        let mut nonce = [0u8; NONCE_SIZE];
        OsRng.fill_bytes(&mut nonce);
        Ok(nonce)
    }

    fn algorithm(&self) -> u8 {
        1 // Algorithm ID for AES-256-GCM
    }
}

/// Generate a random encryption key
pub fn generate_key() -> [u8; KEY_SIZE] {
    let mut key = [0u8; KEY_SIZE];
    OsRng.fill_bytes(&mut key);
    key
}

/// Derive a key from a password (convenience function)
pub fn derive_key_from_password(
    password: &str,
    salt: &[u8],
    iterations: u32,
) -> Result<[u8; KEY_SIZE]> {
    crate::crypto::key_derivation::derive_key(password, salt, iterations)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key() -> [u8; KEY_SIZE] {
        [0x42; KEY_SIZE]
    }

    #[test]
    fn test_encrypt_decrypt() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        let data = b"Secret message";
        let nonce = encryptor.generate_nonce().unwrap();

        let ciphertext = encryptor.encrypt(data, &nonce).unwrap();
        assert_ne!(ciphertext, data);

        let plaintext = encryptor.decrypt(&ciphertext, &nonce).unwrap();
        assert_eq!(plaintext, data);
    }

    #[test]
    fn test_invalid_key_size() {
        let key = [0u8; 16]; // Wrong size
        assert!(AesGcmEncryptor::new(&key).is_err());
    }

    #[test]
    fn test_wrong_nonce() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        let data = b"Secret";
        let nonce1 = encryptor.generate_nonce().unwrap();
        let nonce2 = encryptor.generate_nonce().unwrap();

        let ciphertext = encryptor. encrypt(data, &nonce1).unwrap();
        
        // Decrypting with wrong nonce should fail
        assert!(encryptor.decrypt(&ciphertext, &nonce2).is_err());
    }

    #[test]
    fn test_corrupted_ciphertext() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        let data = b"Secret message";
        let nonce = encryptor.generate_nonce().unwrap();

        let mut ciphertext = encryptor.encrypt(data, &nonce).unwrap();
        
        // Corrupt the ciphertext
        ciphertext[0] ^= 0xFF;

        // Should fail authentication
        assert!(encryptor.decrypt(&ciphertext, &nonce).is_err());
    }

    #[test]
    fn test_empty_data() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        let data = b"";
        let nonce = encryptor.generate_nonce().unwrap();

        let ciphertext = encryptor.encrypt(data, &nonce).unwrap();
        let plaintext = encryptor.decrypt(&ciphertext, &nonce).unwrap();
        assert_eq!(plaintext, data);
    }

    #[test]
    fn test_large_data() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        let data = vec![0x42u8; 1024 * 1024]; // 1 MB
        let nonce = encryptor.generate_nonce().unwrap();

        let ciphertext = encryptor.encrypt(&data, &nonce).unwrap();
        let plaintext = encryptor.decrypt(&ciphertext, &nonce).unwrap();
        assert_eq!(plaintext, data);
    }

    #[test]
    fn test_unique_nonces() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        
        let nonce1 = encryptor. generate_nonce().unwrap();
        let nonce2 = encryptor.generate_nonce().unwrap();
        
        assert_ne!(nonce1, nonce2);
    }

    #[test]
    fn test_encrypt_in_place() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        let nonce = encryptor.generate_nonce().unwrap();
        
        let mut buffer = b"Secret data".to_vec();
        let original = buffer.clone();

        encryptor.encrypt_in_place(&nonce, b"", &mut buffer).unwrap();
        assert_ne!(buffer, original);

        encryptor.decrypt_in_place(&nonce, b"", &mut buffer).unwrap();
        assert_eq!(buffer, original);
    }

    #[test]
    fn test_generate_key() {
        let key1 = generate_key();
        let key2 = generate_key();
        
        assert_eq!(key1.len(), KEY_SIZE);
        assert_ne!(key1, key2);
    }

    #[test]
    fn test_algorithm_id() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        assert_eq!(encryptor.algorithm(), 1);
    }

    #[test]
    fn test_deterministic_encryption() {
        let encryptor = AesGcmEncryptor::new(&test_key()).unwrap();
        let data = b"Same data";
        let nonce = [0x11; NONCE_SIZE];

        let ciphertext1 = encryptor.encrypt(data, &nonce).unwrap();
        let ciphertext2 = encryptor.encrypt(data, &nonce).unwrap();

        // Same nonce should produce same ciphertext (but don't do this in practice!)
        assert_eq!(ciphertext1, ciphertext2);
    }
}