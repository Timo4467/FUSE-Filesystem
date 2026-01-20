//! Key derivation functions for password-based encryption. 
//!
//!  Provides PBKDF2 key derivation for converting passwords into
//! cryptographic keys suitable for AES-256-GCM encryption. 

use aes_gcm::aead::rand_core::{OsRng, RngCore};

use crate::crypto::KEY_SIZE;
use crate::error::{DedupError, Result};

/// Default PBKDF2 iterations (100,000)
pub const DEFAULT_ITERATIONS:  u32 = 100_000;

/// Recommended salt size in bytes
pub const SALT_SIZE: usize = 32;

/// Key derivation method
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDerivation {
    /// PBKDF2 with SHA-256
    Pbkdf2Sha256,
}

/// Derive a key from a password using PBKDF2-SHA256
///
/// # Arguments
///
/// * `password` - User password
/// * `salt` - Random salt (should be at least 32 bytes)
/// * `iterations` - Number of iterations (higher = more secure but slower)
///
/// # Security
///
/// - Use at least 100,000 iterations for good security
/// - Salt should be randomly generated and stored
/// - Each password should use a unique salt
pub fn derive_key(password: &str, salt: &[u8], iterations: u32) -> Result<[u8; KEY_SIZE]> {
    if salt.len() < 16 {
        return Err(DedupError::Crypto(
            "Salt too short (minimum 16 bytes)".to_string(),
        ));
    }

    if iterations < 10_000 {
        return Err(DedupError::Crypto(
            "Iteration count too low (minimum 10,000)".to_string(),
        ));
    }

    let mut key = [0u8; KEY_SIZE];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password.as_bytes(), salt, iterations, &mut key);

    Ok(key)
}

/// Generate a random salt for key derivation
pub fn generate_salt() -> [u8; SALT_SIZE] {
    let mut salt = [0u8; SALT_SIZE];
    OsRng. fill_bytes(&mut salt);
    salt
}

/// Key derivation context for managing password-based encryption
pub struct KeyDerivationContext {
    salt: Vec<u8>,
    iterations:  u32,
    method: KeyDerivation,
}

impl KeyDerivationContext {
    /// Create a new key derivation context with random salt
    pub fn new(iterations: u32) -> Self {
        Self {
            salt: generate_salt().to_vec(),
            iterations,
            method: KeyDerivation::Pbkdf2Sha256,
        }
    }

    /// Create a context with existing salt
    pub fn with_salt(salt: Vec<u8>, iterations: u32) -> Result<Self> {
        if salt.len() < 16 {
            return Err(DedupError::Crypto(
                "Salt too short (minimum 16 bytes)".to_string(),
            ));
        }

        Ok(Self {
            salt,
            iterations,
            method: KeyDerivation::Pbkdf2Sha256,
        })
    }

    /// Derive a key from a password
    pub fn derive(&self, password: &str) -> Result<[u8; KEY_SIZE]> {
        match self.method {
            KeyDerivation::Pbkdf2Sha256 => derive_key(password, &self. salt, self.iterations),
        }
    }

    /// Get the salt
    pub fn salt(&self) -> &[u8] {
        &self.salt
    }

    /// Get the iteration count
    pub fn iterations(&self) -> u32 {
        self.iterations
    }

    /// Verify a password by deriving and comparing
    pub fn verify(&self, password: &str, expected_key: &[u8; KEY_SIZE]) -> Result<bool> {
        let derived = self.derive(password)?;
        Ok(derived == *expected_key)
    }
}

/// Estimate PBKDF2 computation time
///
/// Returns approximate time in milliseconds for the given iteration count
pub fn estimate_pbkdf2_time(iterations: u32) -> u64 {
    // Rough estimate: ~1ms per 1000 iterations on modern CPU
    (iterations as u64) / 1000
}

/// Recommend iteration count based on target computation time
///
/// # Arguments
///
/// * `target_ms` - Target computation time in milliseconds
pub fn recommend_iterations(target_ms: u64) -> u32 {
    let base = (target_ms * 1000) as u32;
    base. max(100_000) // At least 100,000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_derive_key() {
        let password = "test_password";
        let salt = generate_salt();
        let iterations = 10_000;

        let key1 = derive_key(password, &salt, iterations).unwrap();
        let key2 = derive_key(password, &salt, iterations).unwrap();

        assert_eq!(key1, key2);
        assert_eq!(key1.len(), KEY_SIZE);
    }

    #[test]
    fn test_different_passwords() {
        let salt = generate_salt();
        let iterations = 10_000;

        let key1 = derive_key("password1", &salt, iterations).unwrap();
        let key2 = derive_key("password2", &salt, iterations).unwrap();

        assert_ne!(key1, key2);
    }

    #[test]
    fn test_different_salts() {
        let password = "test_password";
        let salt1 = generate_salt();
        let salt2 = generate_salt();
        let iterations = 10_000;

        let key1 = derive_key(password, &salt1, iterations).unwrap();
        let key2 = derive_key(password, &salt2, iterations).unwrap();

        assert_ne!(key1, key2);
    }

    #[test]
    fn test_different_iterations() {
        let password = "test_password";
        let salt = generate_salt();

        let key1 = derive_key(password, &salt, 10_000).unwrap();
        let key2 = derive_key(password, &salt, 20_000).unwrap();

        assert_ne!(key1, key2);
    }

    #[test]
    fn test_salt_too_short() {
        let password = "test_password";
        let salt = [0u8; 8]; // Too short
        let iterations = 10_000;

        assert!(derive_key(password, &salt, iterations).is_err());
    }

    #[test]
    fn test_iterations_too_low() {
        let password = "test_password";
        let salt = generate_salt();
        let iterations = 1_000; // Too low

        assert!(derive_key(password, &salt, iterations).is_err());
    }

    #[test]
    fn test_generate_salt() {
        let salt1 = generate_salt();
        let salt2 = generate_salt();

        assert_eq!(salt1.len(), SALT_SIZE);
        assert_ne!(salt1, salt2);
    }

    #[test]
    fn test_key_derivation_context() {
        let ctx = KeyDerivationContext::new(10_000);
        let password = "my_password";

        let key1 = ctx.derive(password).unwrap();
        let key2 = ctx.derive(password).unwrap();

        assert_eq!(key1, key2);
    }

    #[test]
    fn test_context_with_salt() {
        let salt = generate_salt().to_vec();
        let ctx = KeyDerivationContext::with_salt(salt. clone(), 10_000).unwrap();

        assert_eq!(ctx.salt(), &salt);
        assert_eq!(ctx.iterations(), 10_000);
    }

    #[test]
    fn test_verify_password() {
        let ctx = KeyDerivationContext::new(10_000);
        let password = "correct_password";
        let key = ctx.derive(password).unwrap();

        assert!(ctx. verify(password, &key).unwrap());
        assert!(!ctx.verify("wrong_password", &key).unwrap());
    }

    #[test]
    fn test_estimate_time() {
        let time = estimate_pbkdf2_time(100_000);
        assert!(time > 0);
        assert!(time < 1000); // Should be less than 1 second
    }

    #[test]
    fn test_recommend_iterations() {
        let iterations = recommend_iterations(100);
        assert!(iterations >= 100_000);

        let iterations2 = recommend_iterations(500);
        assert!(iterations2 >= iterations);
    }

    #[test]
    fn test_context_invalid_salt() {
        let short_salt = vec![0u8; 8];
        assert!(KeyDerivationContext::with_salt(short_salt, 10_000).is_err());
    }

    #[test]
    fn test_empty_password() {
        let salt = generate_salt();
        let key = derive_key("", &salt, 10_000).unwrap();
        assert_eq!(key.len(), KEY_SIZE);
    }
}