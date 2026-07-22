//! ContextFlow app core.
//!
//! Platform-agnostic heart of the Android app: the local encrypted vault, the
//! on-device pre-filter, and the client-side types for the backend extraction
//! contract. Deliberately has NO network or Tauri dependency — the Tauri shell
//! owns HTTP, the Android Keystore, Gmail OAuth, and the sync scheduler, and
//! calls into this crate.
//!
//! Scope: Workflow #1 (subscription/renewal detection) only, per
//! `workflow-1-architecture.md`. Nothing here is pre-built for #2/#3.

pub mod contract;
pub mod crypto;
pub mod errors;
pub mod prefilter;
pub mod store;
pub mod vault;

pub use errors::VaultError;

/// End-to-end helper the shell can call per detected email, wiring the local
/// steps together in the order `workflow-1-architecture.md §1` specifies:
/// pre-filter → (caller does the cloud extract) → map + gate → store + log.
///
/// The network call is intentionally NOT here: the shell owns it, so this
/// crate stays testable and network-free. The shell does:
///   1. `prefilter::evaluate(...)` — skip if not passed.
///   2. call the proxy `/v1/extract` with the snippet.
///   3. `ingest_extraction(...)` with the result.
pub fn ingest_extraction(
    store: &store::VaultStore,
    extraction: &contract::Extraction,
    source_email_id: impl Into<String>,
    gate: f64,
) -> Result<vault::RecurringCommitment, VaultError> {
    let commitment = vault::commitment_from_extraction(extraction, source_email_id, gate);
    store.insert_detected(commitment)
}
