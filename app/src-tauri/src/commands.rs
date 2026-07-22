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
    let token = state
        .tokens
        .get()
        .ok_or_else(|| "no device token; not registered".to_string())?;

    // Bounded recent window on first run (last 90 days) is enforced inside the
    // Gmail client (workflow-1 §3), not here.
    let emails: Vec<RawEmail> = state.gmail.fetch_recent().await.map_err(|e| e.to_string())?;

    let mut ingested = 0usize;
    for email in &emails {
        // 1. Local pre-filter — most mail stops here, no cloud call, no cost.
        let pre = prefilter::evaluate(&EmailPreview {
            sender: &email.sender,
            subject: &email.subject,
            body: &email.body,
        });
        if !pre.passed {
            continue;
        }

        // 2. Cloud extract — only the redacted snippet crosses the network.
        let req = ExtractRequest::subscription(
            ExtractInput {
                subject: email.subject.clone(),
                body_snippet: pre.snippet,
                received_at: email.received_at.clone(),
            },
            ModelTier::Standard, // premium only when the user toggles per-task
        );
        let resp = state.backend.extract(&token, &req).await.map_err(|e| e.to_string())?;

        // 3. Ingest: map + confidence-gate + store + log (all in core).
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