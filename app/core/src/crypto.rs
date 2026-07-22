//! At-rest encryption for the vault.
//!
//! The master key never lives in this crate's storage. It's supplied by a
//! `KeyProvider`. On Android the real provider is backed by the Keystore
//! (implemented in the Tauri layer); in tests we use an in-memory key.
//!
//! Encryption is AES-256-GCM. Each blob gets a fresh random 96-bit nonce,
//! stored as a prefix on the ciphertext: `[nonce (12 bytes)] || [ciphertext]`.

use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{AeadCore, Aes256Gcm, Key, Nonce};

use crate::errors::VaultError;

/// Supplies the 32-byte master key. Implementations decide where the key
/// actually lives (Android Keystore, OS keychain, test buffer).
pub trait KeyProvider: Send + Sync {
    fn master_key(&self) -> [u8; 32];
}

/// Dev/test key provider. NEVER used on device — the Android build injects a
/// Keystore-backed provider instead.
pub struct InMemoryKey(pub [u8; 32]);

impl InMemoryKey {
    pub fn random() -> Self {
        let mut k = [0u8; 32];
        use rand::RngCore;
        rand::rngs::OsRng.fill_bytes(&mut k);
        InMemoryKey(k)
    }
}

impl KeyProvider for InMemoryKey {
    fn master_key(&self) -> [u8; 32] {
        self.0
    }
}

const NONCE_LEN: usize = 12;

pub fn encrypt(key: &dyn KeyProvider, plaintext: &[u8]) -> Result<Vec<u8>, VaultError> {
    let raw = key.master_key();
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&raw));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let ct = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|_| VaultError::Crypto("encrypt failed".into()))?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(nonce.as_slice());
    out.extend_from_slice(&ct);
    Ok(out)
}

pub fn decrypt(key: &dyn KeyProvider, blob: &[u8]) -> Result<Vec<u8>, VaultError> {
    if blob.len() < NONCE_LEN {
        return Err(VaultError::Crypto("blob too short".into()));
    }
    let (nonce_bytes, ct) = blob.split_at(NONCE_LEN);
    let raw = key.master_key();
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&raw));
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, ct)
        .map_err(|_| VaultError::Crypto("decrypt failed (wrong key or corrupt data)".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let key = InMemoryKey::random();
        let msg = b"recurring commitment payload";
        let blob = encrypt(&key, msg).unwrap();
        assert_ne!(&blob[12..], &msg[..]); // actually encrypted
        let back = decrypt(&key, &blob).unwrap();
        assert_eq!(back, msg);
    }

    #[test]
    fn wrong_key_fails() {
        let a = InMemoryKey::random();
        let b = InMemoryKey::random();
        let blob = encrypt(&a, b"secret").unwrap();
        assert!(decrypt(&b, &blob).is_err());
    }

    #[test]
    fn nonce_differs_per_call() {
        let key = InMemoryKey::random();
        let one = encrypt(&key, b"same").unwrap();
        let two = encrypt(&key, b"same").unwrap();
        assert_ne!(one, two); // fresh nonce each time
    }
}
