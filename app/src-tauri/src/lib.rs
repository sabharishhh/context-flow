//! Tauri app entry (shared by the Android and future desktop targets).
//!
//! Startup order:
//!   1. unseal/create the vault master key from the Keystore;
//!   2. open the encrypted `VaultStore` in the app-private data dir;
//!   3. build the backend client (proxy base URL) and Gmail client;
//!   4. register commands and run.

mod backend;
mod commands;
mod gmail;
mod keystore;
mod gmail_oauth;

use std::sync::Arc;

use backend::BackendClient;
use commands::AppState;
use contextflow_core::store::VaultStore;
use gmail::GmailClient;
use keystore::{AndroidKeystoreKey, AndroidTokenStore, TokenStore};

/// Base URL of the backend proxy. In real builds this is a compile-time env or
/// a config value — never a hardcoded secret (there's no secret here anyway).
fn proxy_base_url() -> String {
    if let Ok(v) = std::env::var("CONTEXTFLOW_PROXY_URL") {
        return v;
    }
    // Env vars set on the host machine never reach the Android app process —
    // it runs in its own sandbox on the emulator/device. So the dev default
    // has to be baked in per-platform instead of relying on env alone.
    // 10.0.2.2 is the Android emulator's special alias for the host machine.
    #[cfg(target_os = "android")]
    {
        "http://10.0.2.2:8787".to_string()
    }
    #[cfg(not(target_os = "android"))]
    {
        "http://localhost:8787".to_string()
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            // 1. master key (Keystore) -> 2. encrypted vault store
            let key = Box::new(AndroidKeystoreKey::load_or_create());
            let data_dir = app
                .path()
                .app_local_data_dir()
                .expect("app local data dir");
            std::fs::create_dir_all(&data_dir).ok();
            let store = VaultStore::open(&data_dir, key);

            // 3. backend + gmail + token custody
            let tokens: Arc<dyn TokenStore> = Arc::new(AndroidTokenStore::new(&data_dir));

            let gmail = GmailClient::new();
            gmail.register_redirect_handler(app);

            let state = AppState {
                store,
                backend: BackendClient::new(proxy_base_url()),
                tokens,
                gmail,
            };
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_commitments,
            commands::summary,
            commands::action_log,
            commands::confirm_commitment,
            commands::dismiss_commitment,
            commands::sync_now,
            commands::connect_gmail,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// Bring `app.path()` into scope for the setup closure.
use tauri::Manager;
