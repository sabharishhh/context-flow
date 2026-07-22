//! Custody of the secrets that must never touch app storage in the clear:
//!   1. the vault master key (feeds `contextflow_core::crypto::KeyProvider`)
//!   2. the backend device token (per backend-proxy-architecture.md §2)
//!   3. the Gmail OAuth access token
//!
//! On Android these live in the Android Keystore (hardware-backed where
//! available). Reaching the Keystore is a JNI / platform call, so the real
//! bodies are wired through Tauri's mobile plugin bridge — marked TODO below.
//! The seams and types are final; only the platform calls are pending.
//!
//! All concrete impls below are STOPGAPS: plain files in app-local storage,
//! not the real Keystore. They exist to unblock running the app end-to-end
//! before real Keystore wiring is built. Replace before shipping anything
//! real — a key/token file readable by anyone with device/adb access defeats
//! the point entirely.

use contextflow_core::crypto::KeyProvider;

pub struct AndroidKeystoreKey {
    key: [u8; 32],
}

impl AndroidKeystoreKey {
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

/// Two DISTINCT credentials, kept explicit rather than a single generic
/// get/set slot — collapsing them into one slot is what caused the bug this
/// revision fixes (Gmail's access token was overwriting the backend device
/// token, since both used to share `get()`/`set()`).
pub trait TokenStore: Send + Sync {
    fn get_device_token(&self) -> Option<String>;
    fn set_device_token(&self, token: &str);

    fn get_gmail_access_token(&self) -> Option<String>;
    fn set_gmail_access_token(&self, token: &str);

    /// Stable per-install device id (client-generated UUID, stored locally).
    fn device_id(&self) -> String;
}

pub struct AndroidTokenStore {
    dir: std::path::PathBuf,
}

impl AndroidTokenStore {
    pub fn new(dir: &std::path::Path) -> Self {
        Self { dir: dir.to_path_buf() }
    }

    fn device_token_path(&self) -> std::path::PathBuf {
        self.dir.join("stopgap_device_token.txt")
    }

    fn gmail_token_path(&self) -> std::path::PathBuf {
        self.dir.join("stopgap_gmail_token.txt")
    }

    fn device_id_path(&self) -> std::path::PathBuf {
        self.dir.join("stopgap_device_id.txt")
    }
}

impl TokenStore for AndroidTokenStore {
    fn get_device_token(&self) -> Option<String> {
        std::fs::read_to_string(self.device_token_path()).ok()
    }

    fn set_device_token(&self, token: &str) {
        let _ = std::fs::write(self.device_token_path(), token);
    }

    fn get_gmail_access_token(&self) -> Option<String> {
        std::fs::read_to_string(self.gmail_token_path()).ok()
    }

    fn set_gmail_access_token(&self, token: &str) {
        let _ = std::fs::write(self.gmail_token_path(), token);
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