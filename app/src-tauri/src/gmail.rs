//! Gmail connector — OAuth (PKCE, Android client, custom-scheme redirect)
//! plus the bounded recent-window fetch. OAuth wiring per workflow-1 §3.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tauri::AppHandle;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::oneshot;

use crate::gmail_oauth;
use crate::keystore::TokenStore;

/// One fetched message, reduced to what the pre-filter needs.
pub struct RawEmail {
    pub id: String,
    pub sender: String,
    pub subject: String,
    pub body: String,
    pub received_at: String,
}

#[derive(Debug, thiserror::Error)]
pub enum GmailError {
    #[error("not connected")]
    NotConnected,
    #[error("oauth error: {0}")]
    OAuth(String),
    #[error("api error: {0}")]
    Api(String),
    #[error("timed out waiting for browser sign-in")]
    Timeout,
}

/// State held while a consent flow is in flight, resolved by the deep-link
/// redirect handler.
struct PendingAuth {
    state: String,
    responder: oneshot::Sender<Result<String, GmailError>>, // resolves with auth code
}

pub struct GmailClient {
    pending: Arc<Mutex<Option<PendingAuth>>>,
}

impl GmailClient {
    pub fn new() -> Self {
        Self { pending: Arc::new(Mutex::new(None)) }
    }

    /// Registers the redirect handler. Call once at app setup, before the
    /// client is moved into managed state.
    pub fn register_redirect_handler(&self, app: &tauri::App) {
        let pending = self.pending.clone();
        app.deep_link().on_open_url(move |event| {
            for url in event.urls() {
                if url.scheme() != "com.contextflow.app" {
                    continue;
                }
                let mut guard = pending.lock().unwrap();
                let Some(p) = guard.take() else { continue };

                let pairs: HashMap<String, String> =
                    url.query_pairs().into_owned().collect();
                let result = match (pairs.get("code"), pairs.get("state")) {
                    (Some(code), Some(state)) if *state == p.state => Ok(code.clone()),
                    (Some(_), Some(_)) => {
                        Err(GmailError::OAuth("state mismatch — possible forged callback".into()))
                    }
                    _ => Err(GmailError::OAuth(
                        pairs.get("error").cloned().unwrap_or_else(|| "missing code".into()),
                    )),
                };
                let _ = p.responder.send(result);
            }
        });
    }

    /// Run the read-only OAuth consent flow: opens the system browser, waits
    /// for the redirect (up to 5 min), exchanges the code, stores the token.
    pub async fn connect(
        &self,
        app: &AppHandle,
        tokens: &dyn TokenStore,
    ) -> Result<(), GmailError> {
        let pkce = gmail_oauth::generate_pkce();
        let state = gmail_oauth::generate_state();
        let (tx, rx) = oneshot::channel();

        {
            let mut guard = self.pending.lock().unwrap();
            *guard = Some(PendingAuth { state: state.clone(), responder: tx });
        }

        let url = gmail_oauth::build_auth_url(&pkce, &state);
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| GmailError::OAuth(format!("failed to open browser: {e}")))?;

        let code = match tokio::time::timeout(std::time::Duration::from_secs(300), rx).await {
            Ok(Ok(Ok(code))) => code,
            Ok(Ok(Err(e))) => return Err(e),
            Ok(Err(_)) => return Err(GmailError::OAuth("redirect channel closed unexpectedly".into())),
            Err(_) => {
                *self.pending.lock().unwrap() = None; // clear stale entry
                return Err(GmailError::Timeout);
            }
        };

        let token_resp = gmail_oauth::exchange_code(&code, &pkce.verifier)
            .await
            .map_err(|e| GmailError::OAuth(e.to_string()))?;

        // STOPGAP: TokenStore only holds one string today, so the refresh
        // token isn't persisted yet. Fine for the current smoke-test slice;
        // real token refresh needs TokenStore to hold both + an expiry.
        tokens.set(&token_resp.access_token);
        Ok(())
    }

    /// Fetch messages in the bounded recent window. TODO(next slice):
    /// implement against the Gmail API using the stored access token.
    pub async fn fetch_recent(&self) -> Result<Vec<RawEmail>, GmailError> {
        unimplemented!("bounded Gmail fetch — next build slice, workflow-1 §3")
    }
}

impl Default for GmailClient {
    fn default() -> Self {
        Self::new()
    }
}