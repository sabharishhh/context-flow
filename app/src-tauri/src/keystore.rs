//! Custody of the two secrets that must never touch app storage in the clear:
//!   1. the vault master key (feeds `contextflow_core::crypto::KeyProvider`)
//!   2. the backend device token
//!
//! On Android both live in the Android Keystore (hardware-backed where
//! available). Reaching the Keystore is a JNI / platform call, so the real
//! bodies are wired through Tauri's mobile plugin bridge — marked TODO below.
//! The seams and types are final; only the platform calls are pending.
//!
//! Both concrete impls below (`AndroidKeystoreKey`, `AndroidTokenStore`) are
//! STOPGAPS: plain files in app-local storage, not the real Keystore. They
//! exist to unblock running the app end-to-end before real Keystore wiring
//! is built. Replace both before shipping anything real — a key/token file
//! readable by anyone with device/adb access defeats the point entirely.

use contextflow_core::crypto::KeyProvider;

/// KeyProvider backed by the Android Keystore.
///
/// The 32-byte master key is generated once, sealed by the Keystore, and
/// unsealed into memory only for the duration of an encrypt/decrypt. It is
/// never written to disk in the clear — once the real Keystore wiring
/// replaces the stopgap below.
pub struct AndroidKeystoreKey {
    // Cached unsealed key for this process lifetime. In the real impl this is
    // populated by a Keystore unwrap call at startup.
    key: [u8; 32],
}

impl AndroidKeystoreKey {
    /// STOPGAP (not secure): reads/writes a 32-byte key to a plain file in
    /// app-local storage. This unblocks running the app end-to-end before
    /// real Keystore wiring exists. TODO(android): replace with a real
    /// Keystore-backed seal/unseal via the Tauri mobile plugin bridge —
    /// do this before shipping anything real, since a key file readable by
    /// anyone with device/adb access defeats the vault's encryption.
    pub fn load_or_create() -> Self {
        Self::load_or_create_at(&Self::stopgap_key_path())
    }

    fn stopgap_key_path() -> std::path::PathBuf {
        std::env::temp_dir().join("contextflow_stopgap_key.bin")
    }

    fn load_or_create_at(path: &std::path::Path) -> Self {
        use rand::RngCore;
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.len() == 32 {
                let mut key = [0u8; 32];
                key.copy_from_slice(&bytes);
                return Self { key };
            }
        }
        let mut key = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key);
        let _ = std::fs::write(path, key);
        Self { key }
    }
}

impl KeyProvider for AndroidKeystoreKey {
    fn master_key(&self) -> [u8; 32] {
        self.key
    }
}

/// Stores/reads the backend device token — and, for now, the Gmail OAuth
/// access token too (see the STOPGAP note in `gmail.rs::connect`, which only
/// persists a single string here; the refresh token isn't kept yet).
pub trait TokenStore: Send + Sync {
    fn get(&self) -> Option<String>;
    fn set(&self, token: &str);
    /// Stable per-install device id (client-generated UUID, stored locally).
    fn device_id(&self) -> String;
}

/// STOPGAP (not secure): plain files in app-local storage, same caveat as
/// `AndroidKeystoreKey` above. TODO(android): replace with real
/// Keystore-backed storage before shipping anything real.
pub struct AndroidTokenStore {
    dir: std::path::PathBuf,
}

impl AndroidTokenStore {
    pub fn new(dir: &std::path::Path) -> Self {
        Self { dir: dir.to_path_buf() }
    }

    fn token_path(&self) -> std::path::PathBuf {
        self.dir.join("stopgap_gmail_token.txt")
    }

    fn device_id_path(&self) -> std::path::PathBuf {
        self.dir.join("stopgap_device_id.txt")
    }
}

impl TokenStore for AndroidTokenStore {
    fn get(&self) -> Option<String> {
        std::fs::read_to_string(self.token_path()).ok()
    }

    fn set(&self, token: &str) {
        let _ = std::fs::write(self.token_path(), token);
    }

    fn device_id(&self) -> String {
        if let Ok(id) = std::fs::read_to_string(self.device_id_path()) {
            return id;
        }
        let id = uuid::Uuid::new_v4().to_string();
        let _ = std::fs::write(self.device_id_path(), &id);
        id
    }
}