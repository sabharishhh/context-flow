//! The command surface the WebView (the two mockups) calls.
//!
//! Screen mapping:
//!   - Connect screen  -> `connect_gmail` (OAuth) then `sync_now`
//!   - Vault screen     -> `list_commitments`, `summary`
//!   - Confirm sheet    -> `confirm_commitment`, `dismiss_commitment`
//!
//! Every side-effecting path here goes through the core's log+gate, so the
//! approval gate and action log from `workflow-1-architecture.md §6` hold.

use std::sync::Arc;

use contextflow_core::contract::{ExtractInput, ExtractRequest, ModelTier};
use contextflow_core::prefilter::{self, EmailPreview};
use contextflow_core::store::{LogEntry, VaultStore};
use contextflow_core::vault::{
    monthly_confirmed_total_minor, CommitmentStatus, RecurringCommitment,
    DEFAULT_CONFIDENCE_GATE,
};
use serde::Serialize;
use uuid::Uuid;

use crate::backend::BackendClient;
use crate::gmail::{GmailClient, RawEmail};
use crate::keystore::TokenStore;

/// App-wide handles, built at startup and shared into commands via Tauri state.
pub struct AppState {
    pub store: VaultStore,
    pub backend: BackendClient,
    pub tokens: Arc<dyn TokenStore>,
    pub gmail: GmailClient,
}

#[derive(Serialize)]
pub struct Summary {
    pub monthly_confirmed_minor: i64,
    pub confirmed_count: usize,
    pub pending_count: usize,
}

// ---- Vault screen reads ----

#[tauri::command]
pub fn list_commitments(state: tauri::State<AppState>) -> Result<Vec<RecurringCommitment>, String> {
    state.store.load_commitments().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn summary(state: tauri::State<AppState>) -> Result<Summary, String> {
    let items = state.store.load_commitments().map_err(|e| e.to_string())?;
    Ok(Summary {
        monthly_confirmed_minor: monthly_confirmed_total_minor(&items),
        confirmed_count: items
            .iter()
            .filter(|c| c.status == CommitmentStatus::Confirmed)
            .count(),
        pending_count: items
            .iter()
            .filter(|c| c.status == CommitmentStatus::PendingReview)
            .count(),
    })
}

#[tauri::command]
pub fn action_log(state: tauri::State<AppState>) -> Result<Vec<LogEntry>, String> {
    state.store.load_log().map_err(|e| e.to_string())
}

// ---- Confirm sheet: the approval gate resolving ----

#[tauri::command]
pub fn confirm_commitment(
    state: tauri::State<AppState>,
    id: Uuid,
) -> Result<RecurringCommitment, String> {
    state.store.confirm(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn dismiss_commitment(
    state: tauri::State<AppState>,
    id: Uuid,
) -> Result<RecurringCommitment, String> {
    state.store.dismiss(id).map_err(|e| e.to_string())
}

// ---- Sync: pre-filter -> extract -> ingest, per workflow-1 §1 ----

#[tauri::command]
pub async fn sync_now(state: tauri::State<'_, AppState>) -> Result<usize, String> {
    eprintln!("CF_DEBUG: sync_now started");

    let backend_token = match state.tokens.get_device_token() {
        Some(t) => {
            eprintln!("CF_DEBUG: using existing device token");
            t
        }
        None => {
            eprintln!("CF_DEBUG: no device token, registering...");
            let device_id = state.tokens.device_id();
            let resp = state
                .backend
                .register(&device_id)
                .await
                .map_err(|e| {
                    eprintln!("CF_DEBUG: register FAILED: {e}");
                    e.to_string()
                })?;
            eprintln!("CF_DEBUG: register succeeded, token stored");
            state.tokens.set_device_token(&resp.device_token);
            resp.device_token
        }
    };

    let gmail_token = state
        .tokens
        .get_gmail_access_token()
        .ok_or_else(|| "Gmail not connected".to_string())?;
    eprintln!("CF_DEBUG: have gmail token, calling fetch_recent...");

    let emails: Vec<RawEmail> = state
        .gmail
        .fetch_recent(&gmail_token)
        .await
        .map_err(|e| {
            eprintln!("CF_DEBUG: fetch_recent FAILED: {e}");
            e.to_string()
        })?;
    eprintln!("CF_DEBUG: fetch_recent returned {} emails", emails.len());

    let mut ingested = 0usize;
    for email in &emails {
        let pre = prefilter::evaluate(&EmailPreview {
            sender: &email.sender,
            subject: &email.subject,
            body: &email.body,
        });
        if !pre.passed {
            continue;
        }
        eprintln!("CF_DEBUG: calling extract for email id={}", email.id);

        let req = ExtractRequest::subscription(
            ExtractInput {
                subject: email.subject.clone(),
                body_snippet: pre.snippet,
                received_at: email.received_at.clone(),
            },
            ModelTier::Standard,
        );
        let resp = state
            .backend
            .extract(&backend_token, &req)
            .await
            .map_err(|e| {
                eprintln!("CF_DEBUG: extract FAILED: {e}");
                e.to_string()
            })?;

        if let Some(extraction) = resp.extraction {
            if resp.match_.0 {
                contextflow_core::ingest_extraction(
                    &state.store,
                    &extraction,
                    email.id.clone(),
                    DEFAULT_CONFIDENCE_GATE,
                )
                .map_err(|e| e.to_string())?;
                ingested += 1;
            }
        }
    }
    eprintln!("CF_DEBUG: sync_now finished, ingested={ingested}");
    Ok(ingested)
}

/// Kicks off the Gmail OAuth flow (read-only scope). Returns when the account
/// is connected; the WebView then calls `sync_now`.
#[tauri::command]
pub async fn connect_gmail(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    state
        .gmail
        .connect(&app, state.tokens.as_ref())
        .await
        .map_err(|e| e.to_string())
}