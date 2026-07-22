//! PKCE OAuth 2.0 for the Gmail read-only scope, Android client type (no
//! client secret — Google verifies via package name + signing fingerprint).
//! Pure logic here: URL building, PKCE, token exchange. No device/UI code.

use base64::Engine;
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const SCOPE: &str = "https://www.googleapis.com/auth/gmail.readonly";
const REDIRECT_URI: &str = "com.contextflow.app:/oauth2redirect";

// TODO: paste the Android-type OAuth Client ID from Google Cloud Console.
pub const CLIENT_ID: &str = "1006945133667-n31v38rtacu8emfjnn746ma0b8bj4fik.apps.googleusercontent.com";

pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

pub fn generate_pkce() -> Pkce {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);

    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hasher.finalize());

    Pkce { verifier, challenge }
}

/// Random per-attempt state string, checked on redirect to guard against
/// a stale/forged callback.
pub fn generate_state() -> String {
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub fn build_auth_url(pkce: &Pkce, state: &str) -> String {
    format!(
        "{base}?client_id={cid}&redirect_uri={redir}&response_type=code&scope={scope}\
         &code_challenge={challenge}&code_challenge_method=S256&state={state}\
         &access_type=offline&prompt=consent",
        base = AUTH_ENDPOINT,
        cid = urlencoding::encode(CLIENT_ID),
        redir = urlencoding::encode(REDIRECT_URI),
        scope = urlencoding::encode(SCOPE),
        challenge = pkce.challenge,
        state = urlencoding::encode(state),
    )
}

#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>, // only present on first exchange
    pub expires_in: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum OAuthError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("token endpoint returned {0}: {1}")]
    TokenExchangeFailed(u16, String),
}

/// Exchange the authorization code for tokens. PKCE verifier substitutes for
/// a client secret — Android clients don't have one.
pub async fn exchange_code(
    code: &str,
    pkce_verifier: &str,
) -> Result<TokenResponse, OAuthError> {
    let client = reqwest::Client::new();
    let resp = client
        .post(TOKEN_ENDPOINT)
        .form(&[
            ("client_id", CLIENT_ID),
            ("code", code),
            ("code_verifier", pkce_verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", REDIRECT_URI),
        ])
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(OAuthError::TokenExchangeFailed(status, body));
    }
    Ok(resp.json::<TokenResponse>().await?)
}

/// Refresh an expired access token.
pub async fn refresh_access_token(refresh_token: &str) -> Result<TokenResponse, OAuthError> {
    let client = reqwest::Client::new();
    let resp = client
        .post(TOKEN_ENDPOINT)
        .form(&[
            ("client_id", CLIENT_ID),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(OAuthError::TokenExchangeFailed(status, body));
    }
    Ok(resp.json::<TokenResponse>().await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_verifier_meets_rfc7636_bounds() {
        let p = generate_pkce();
        assert!(p.verifier.len() >= 43 && p.verifier.len() <= 128);
        assert!(!p.verifier.contains('+') && !p.verifier.contains('/') && !p.verifier.contains('='));
    }

    #[test]
    fn auth_url_has_required_params() {
        let pkce = generate_pkce();
        let url = build_auth_url(&pkce, "somestate");
        assert!(url.starts_with(AUTH_ENDPOINT));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("access_type=offline"));
    }

    #[test]
    fn state_is_unique_per_call() {
        assert_ne!(generate_state(), generate_state());
    }
}