//! HTTP client for the backend proxy. This is the ONLY place the app talks to
//! the proxy, and it talks *only* the shapes in `backend-proxy-architecture.md
//! §3`. It never sees a raw model API key — that lives behind the proxy.
//!
//! The core crate stays network-free on purpose; this wrapper adds the wire.

use contextflow_core::contract::{
    ExtractRequest, ExtractResponse, RegisterRequest, RegisterResponse,
};

#[derive(Debug, thiserror::Error)]
pub enum BackendError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("unauthorized (401) — device token invalid; re-register")]
    Unauthorized,
    #[error("rate limited (429) for this device/tier")]
    RateLimited,
    #[error("upstream model call failed (500)")]
    Upstream,
    #[error("unexpected status: {0}")]
    Unexpected(u16),
}

pub struct BackendClient {
    base_url: String,
    http: reqwest::Client,
}

impl BackendClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            http: reqwest::Client::new(),
        }
    }

    /// POST /v1/register — called once, on first launch. The returned token is
    /// then stored in the Android Keystore by the caller (see keystore.rs).
    pub async fn register(&self, device_id: &str) -> Result<RegisterResponse, BackendError> {
        let resp = self
            .http
            .post(format!("{}/v1/register", self.base_url))
            .json(&RegisterRequest {
                device_id: device_id.to_string(),
            })
            .send()
            .await?;
        map_status(resp.status())?;
        Ok(resp.json::<RegisterResponse>().await?)
    }

    /// POST /v1/extract — one call per pre-filtered email. `token` is the
    /// device token; `req` is built from the local pre-filter snippet.
    pub async fn extract(
        &self,
        token: &str,
        req: &ExtractRequest,
    ) -> Result<ExtractResponse, BackendError> {
        let resp = self
            .http
            .post(format!("{}/v1/extract", self.base_url))
            .bearer_auth(token)
            .json(req)
            .send()
            .await?;
        map_status(resp.status())?;
        // ExtractResponse has a hand-written Deserialize so `match` maps cleanly.
        let text = resp.text().await?;
        let parsed: ExtractResponse = serde_json::from_str(&text)
            .map_err(|_| BackendError::Unexpected(200))?;
        Ok(parsed)
    }
}

fn map_status(status: reqwest::StatusCode) -> Result<(), BackendError> {
    match status.as_u16() {
        200 => Ok(()),
        401 => Err(BackendError::Unauthorized),
        429 => Err(BackendError::RateLimited),
        500 => Err(BackendError::Upstream),
        other => Err(BackendError::Unexpected(other)),
    }
}
