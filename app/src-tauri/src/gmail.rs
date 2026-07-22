//! Gmail connector — OAuth (PKCE, Android client, custom-scheme redirect)
//! plus the bounded recent-window fetch, per workflow-1-architecture.md §3.
//!
//! Two-step fetch to keep API calls (and data pulled) low, per the MVP cost
//! principle: list message ids -> cheap metadata-only fetch (sender+subject)
//! -> local prefilter decides relevance -> only THEN fetch the full body for
//! messages that actually look like receipts/renewals. Most inbox volume
//! never reaches the full-body fetch, same spirit as §4's cloud-call
//! discipline, just applied one step earlier.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use contextflow_core::prefilter::{self, EmailPreview};
use serde::Deserialize;
use tauri::AppHandle;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::oneshot;

use crate::gmail_oauth;
use crate::keystore::TokenStore;

const GMAIL_API_BASE: &str = "https://gmail.googleapis.com/gmail/v1/users/me";
/// Bounded recent window per workflow-1 §3 — not full mailbox history.
const WINDOW_DAYS: u32 = 90;
/// Not in the architecture doc; added here as a sane safety cap so a huge
/// inbox can't turn first sync into an unbounded fetch. Tune later.
const MAX_MESSAGES: usize = 300;

/// One fetched message, reduced to what the pre-filter needs.
pub struct RawEmail {
    pub id: String,
    pub sender: String,
    pub subject: String,
    pub body: String,
    pub received_at: String, // ISO 8601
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
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
}

struct PendingAuth {
    state: String,
    responder: oneshot::Sender<Result<String, GmailError>>,
}

pub struct GmailClient {
    pending: Arc<Mutex<Option<PendingAuth>>>,
}

impl GmailClient {
    pub fn new() -> Self {
        Self { pending: Arc::new(Mutex::new(None)) }
    }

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
                *self.pending.lock().unwrap() = None;
                return Err(GmailError::Timeout);
            }
        };

        let token_resp = gmail_oauth::exchange_code(&code, &pkce.verifier)
            .await
            .map_err(|e| GmailError::OAuth(e.to_string()))?;

        // STOPGAP: only the access token is persisted; the refresh token
        // from token_resp.refresh_token isn't kept yet. Fine for this slice
        // — real token refresh needs a second stored value + an expiry.
        tokens.set_gmail_access_token(&token_resp.access_token);
        Ok(())
    }

    /// Fetch messages in the bounded recent window. `access_token` comes from
    /// `TokenStore::get_gmail_access_token()` — the caller (commands.rs)
    /// fetches it and passes it in, so this module stays storage-agnostic.
    pub async fn fetch_recent(&self, access_token: &str) -> Result<Vec<RawEmail>, GmailError> {
        let client = reqwest::Client::new();
        let ids = self.list_recent_ids(&client, access_token).await?;

        let mut emails = Vec::new();
        for id in ids {
            // 1. Cheap metadata-only fetch (sender + subject only).
            let meta = match self.fetch_message(&client, access_token, &id, "metadata").await {
                Ok(m) => m,
                Err(_) => continue, // skip unreadable message, don't fail the whole sync
            };
            let sender = header(&meta, "From").unwrap_or_default();
            let subject = header(&meta, "Subject").unwrap_or_default();

            // 2. Local prefilter decides relevance using sender+subject only
            // (body is irrelevant to `passed`, only to the snippet it cuts).
            let cheap_check = prefilter::evaluate(&EmailPreview {
                sender: &sender,
                subject: &subject,
                body: "",
            });
            if !cheap_check.passed {
                continue;
            }

            // 3. Only now fetch the full body, for messages that passed.
            let full = match self.fetch_message(&client, access_token, &id, "full").await {
                Ok(m) => m,
                Err(_) => continue,
            };
            let body = extract_plain_text(&full);
            let received_at = internal_date_to_iso8601(full.internal_date.as_deref());

            emails.push(RawEmail { id, sender, subject, body, received_at });
        }

        Ok(emails)
    }

    async fn list_recent_ids(
        &self,
        client: &reqwest::Client,
        access_token: &str,
    ) -> Result<Vec<String>, GmailError> {
        let mut ids = Vec::new();
        let mut page_token: Option<String> = None;

        loop {
            let mut url = format!(
                "{GMAIL_API_BASE}/messages?q=newer_than:{WINDOW_DAYS}d&maxResults=100"
            );
            if let Some(tok) = &page_token {
                url.push_str(&format!("&pageToken={}", urlencoding::encode(tok)));
            }

            let resp = client.get(&url).bearer_auth(access_token).send().await?;
            if !resp.status().is_success() {
                return Err(GmailError::Api(format!(
                    "list failed: {}",
                    resp.status()
                )));
            }
            let list: ListResponse = resp.json().await?;

            for m in list.messages.unwrap_or_default() {
                ids.push(m.id);
                if ids.len() >= MAX_MESSAGES {
                    return Ok(ids);
                }
            }

            match list.next_page_token {
                Some(t) => page_token = Some(t),
                None => break,
            }
        }
        Ok(ids)
    }

    async fn fetch_message(
        &self,
        client: &reqwest::Client,
        access_token: &str,
        id: &str,
        format: &str,
    ) -> Result<GmailMessage, GmailError> {
        let url = if format == "metadata" {
            format!(
                "{GMAIL_API_BASE}/messages/{id}?format=metadata\
                 &metadataHeaders=Subject&metadataHeaders=From&metadataHeaders=Date"
            )
        } else {
            format!("{GMAIL_API_BASE}/messages/{id}?format=full")
        };
        let resp = client.get(&url).bearer_auth(access_token).send().await?;
        if !resp.status().is_success() {
            return Err(GmailError::Api(format!(
                "get message {id} failed: {}",
                resp.status()
            )));
        }
        Ok(resp.json::<GmailMessage>().await?)
    }
}

impl Default for GmailClient {
    fn default() -> Self {
        Self::new()
    }
}

// ---- Gmail API response shapes (only the fields we use) ----

#[derive(Debug, Deserialize)]
struct ListResponse {
    messages: Option<Vec<MessageRef>>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MessageRef {
    id: String,
}

#[derive(Debug, Deserialize)]
struct GmailMessage {
    #[serde(rename = "internalDate")]
    internal_date: Option<String>, // epoch millis, as a string
    payload: Option<GmailPart>,
}

#[derive(Debug, Deserialize)]
struct GmailPart {
    #[serde(rename = "mimeType")]
    mime_type: Option<String>,
    headers: Option<Vec<GmailHeader>>,
    body: Option<GmailBody>,
    parts: Option<Vec<GmailPart>>,
}

#[derive(Debug, Deserialize)]
struct GmailHeader {
    name: String,
    value: String,
}

#[derive(Debug, Deserialize)]
struct GmailBody {
    data: Option<String>, // base64url, no padding
}

fn header(msg: &GmailMessage, name: &str) -> Option<String> {
    msg.payload
        .as_ref()?
        .headers
        .as_ref()?
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case(name))
        .map(|h| h.value.clone())
}

/// Walks the MIME tree for a text/plain part, falling back to a naive
/// tag-stripped text/html part if that's all there is. Simplified on
/// purpose — good enough for the pre-filter's snippet extraction, not a
/// general MIME renderer.
fn extract_plain_text(msg: &GmailMessage) -> String {
    fn walk<'a>(part: &'a GmailPart, want_mime: &str) -> Option<&'a GmailPart> {
        if part.mime_type.as_deref() == Some(want_mime) && part.body.as_ref()?.data.is_some() {
            return Some(part);
        }
        for child in part.parts.as_ref()?.iter() {
            if let Some(found) = walk(child, want_mime) {
                return Some(found);
            }
        }
        None
    }

    let Some(payload) = &msg.payload else { return String::new() };

    if let Some(part) = walk(payload, "text/plain") {
        return decode_gmail_body(part.body.as_ref().unwrap().data.as_deref().unwrap_or(""));
    }
    if let Some(part) = walk(payload, "text/html") {
        let html = decode_gmail_body(part.body.as_ref().unwrap().data.as_deref().unwrap_or(""));
        return strip_html_tags(&html);
    }
    String::new()
}

fn decode_gmail_body(data: &str) -> String {
    use base64::Engine;
    // Gmail's "web-safe base64" sometimes arrives without padding; pad it out
    // to a multiple of 4 before decoding with the URL-safe engine.
    let mut padded = data.replace('\n', "");
    while padded.len() % 4 != 0 {
        padded.push('=');
    }
    base64::engine::general_purpose::URL_SAFE
        .decode(padded)
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
        .unwrap_or_default()
}

/// Deliberately simple — strips tags with no CSS/script awareness. Good
/// enough since only the pre-filter's snippet-window logic reads this text,
/// not a renderer.
fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

fn internal_date_to_iso8601(millis: Option<&str>) -> String {
    millis
        .and_then(|s| s.parse::<i64>().ok())
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_default()
}