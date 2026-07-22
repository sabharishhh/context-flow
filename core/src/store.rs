//! Local, encrypted-at-rest persistence for the vault.
//!
//! MVP choice: the commitment set and the action log are each serialized to
//! JSON and encrypted as a single AES-256-GCM blob on disk. For a handful of
//! subscriptions this is the smallest thing that works and is fully local +
//! encrypted from the first release (an MVP "do", not deferrable like local
//! inference). It sits behind a small API so it can be swapped for SQLCipher
//! later without touching callers.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::crypto::{decrypt, encrypt, KeyProvider};
use crate::errors::VaultError;
use crate::vault::{CommitmentStatus, RecurringCommitment};

/// Append-only record of everything the system did. Per architecture §6:
/// every write is logged; auto-writes stay visible and reversible.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub action: LogAction,
    pub commitment_id: Uuid,
    /// Email reference the detection came from (never content).
    pub source_email_id: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogAction {
    /// Auto-written because confidence >= gate.
    AutoWritten,
    /// Surfaced to the user because confidence < gate.
    SurfacedForReview,
    /// User approved a pending item.
    UserConfirmed,
    /// User rejected ("not a subscription").
    UserDismissed,
}

pub struct VaultStore {
    commitments_path: PathBuf,
    log_path: PathBuf,
    key: Box<dyn KeyProvider>,
}

impl VaultStore {
    /// `dir` is the app's private on-device data dir.
    pub fn open(dir: impl AsRef<Path>, key: Box<dyn KeyProvider>) -> Self {
        let dir = dir.as_ref();
        Self {
            commitments_path: dir.join("commitments.enc"),
            log_path: dir.join("actions.enc"),
            key,
        }
    }

    // ---- commitments ----

    pub fn load_commitments(&self) -> Result<Vec<RecurringCommitment>, VaultError> {
        read_encrypted(&self.commitments_path, self.key.as_ref())
    }

    fn save_commitments(&self, items: &[RecurringCommitment]) -> Result<(), VaultError> {
        write_encrypted(&self.commitments_path, self.key.as_ref(), items)
    }

    /// Insert a freshly detected commitment and log the corresponding action.
    /// High-confidence (`Confirmed`) → `AutoWritten`; else `SurfacedForReview`.
    pub fn insert_detected(
        &self,
        c: RecurringCommitment,
    ) -> Result<RecurringCommitment, VaultError> {
        let action = match c.status {
            CommitmentStatus::Confirmed => LogAction::AutoWritten,
            CommitmentStatus::PendingReview => LogAction::SurfacedForReview,
            CommitmentStatus::Dismissed => LogAction::UserDismissed,
        };
        self.append_log(&c, action)?;

        let mut items = self.load_commitments()?;
        items.push(c.clone());
        self.save_commitments(&items)?;
        Ok(c)
    }

    /// User approves a pending item. This is the approval gate resolving.
    pub fn confirm(&self, id: Uuid) -> Result<RecurringCommitment, VaultError> {
        self.set_status(id, CommitmentStatus::Confirmed, LogAction::UserConfirmed)
    }

    /// User rejects an item.
    pub fn dismiss(&self, id: Uuid) -> Result<RecurringCommitment, VaultError> {
        self.set_status(id, CommitmentStatus::Dismissed, LogAction::UserDismissed)
    }

    fn set_status(
        &self,
        id: Uuid,
        status: CommitmentStatus,
        action: LogAction,
    ) -> Result<RecurringCommitment, VaultError> {
        let mut items = self.load_commitments()?;
        let idx = items
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| VaultError::NotFound(id.to_string()))?;
        items[idx].status = status;
        items[idx].updated_at = Utc::now();
        let updated = items[idx].clone();
        self.append_log(&updated, action)?;
        self.save_commitments(&items)?;
        Ok(updated)
    }

    // ---- log ----

    pub fn load_log(&self) -> Result<Vec<LogEntry>, VaultError> {
        read_encrypted(&self.log_path, self.key.as_ref())
    }

    fn append_log(
        &self,
        c: &RecurringCommitment,
        action: LogAction,
    ) -> Result<(), VaultError> {
        let mut log = self.load_log()?;
        log.push(LogEntry {
            id: Uuid::new_v4(),
            at: Utc::now(),
            action,
            commitment_id: c.id,
            source_email_id: c.source_email_id.clone(),
            confidence: c.confidence,
        });
        write_encrypted(&self.log_path, self.key.as_ref(), &log)
    }
}

// ---- helpers: encrypted JSON blob <-> disk ----

fn read_encrypted<T: for<'de> Deserialize<'de>>(
    path: &Path,
    key: &dyn KeyProvider,
) -> Result<Vec<T>, VaultError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let blob = std::fs::read(path)?;
    let plain = decrypt(key, &blob)?;
    Ok(serde_json::from_slice(&plain)?)
}

fn write_encrypted<T: Serialize>(
    path: &Path,
    key: &dyn KeyProvider,
    items: &[T],
) -> Result<(), VaultError> {
    let plain = serde_json::to_vec(items)?;
    let blob = encrypt(key, &plain)?;
    // Write to a temp file then rename, so a crash mid-write can't corrupt
    // the vault.
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &blob)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{BillingFrequency, Extraction};
    use crate::crypto::InMemoryKey;
    use crate::vault::{commitment_from_extraction, DEFAULT_CONFIDENCE_GATE};

    fn store(dir: &Path) -> VaultStore {
        VaultStore::open(dir, Box::new(InMemoryKey::random()))
    }

    fn ext(conf: f64) -> Extraction {
        Extraction {
            vendor: "Spotify".into(),
            amount: 11.99,
            currency: "USD".into(),
            billing_frequency: BillingFrequency::Monthly,
            next_billing_date: None,
            confidence: conf,
        }
    }

    #[test]
    fn insert_high_confidence_logs_autowrite() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let c = commitment_from_extraction(&ext(0.98), "em1", DEFAULT_CONFIDENCE_GATE);
        s.insert_detected(c).unwrap();

        let items = s.load_commitments().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].status, CommitmentStatus::Confirmed);

        let log = s.load_log().unwrap();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].action, LogAction::AutoWritten);
    }

    #[test]
    fn low_confidence_surfaced_then_confirmed() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let c = commitment_from_extraction(&ext(0.6), "em2", DEFAULT_CONFIDENCE_GATE);
        let id = c.id;
        s.insert_detected(c).unwrap();
        assert_eq!(
            s.load_commitments().unwrap()[0].status,
            CommitmentStatus::PendingReview
        );

        s.confirm(id).unwrap();
        assert_eq!(
            s.load_commitments().unwrap()[0].status,
            CommitmentStatus::Confirmed
        );

        let actions: Vec<_> = s.load_log().unwrap().iter().map(|e| e.action).collect();
        assert_eq!(
            actions,
            vec![LogAction::SurfacedForReview, LogAction::UserConfirmed]
        );
    }

    #[test]
    fn persists_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let key = InMemoryKey::random();
        let raw = key.0;

        {
            let s = VaultStore::open(dir.path(), Box::new(InMemoryKey(raw)));
            let c = commitment_from_extraction(&ext(0.98), "em3", DEFAULT_CONFIDENCE_GATE);
            s.insert_detected(c).unwrap();
        }
        // Reopen with the same key -> data still there and decryptable.
        let s2 = VaultStore::open(dir.path(), Box::new(InMemoryKey(raw)));
        assert_eq!(s2.load_commitments().unwrap().len(), 1);
    }

    #[test]
    fn data_on_disk_is_encrypted() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let c = commitment_from_extraction(&ext(0.98), "em4", DEFAULT_CONFIDENCE_GATE);
        s.insert_detected(c).unwrap();
        let raw = std::fs::read(dir.path().join("commitments.enc")).unwrap();
        // The vendor name must not appear in plaintext on disk.
        assert!(!String::from_utf8_lossy(&raw).contains("Spotify"));
    }

    #[test]
    fn dismiss_marks_dismissed() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let c = commitment_from_extraction(&ext(0.9), "em5", DEFAULT_CONFIDENCE_GATE);
        let id = c.id;
        s.insert_detected(c).unwrap();
        s.dismiss(id).unwrap();
        assert_eq!(
            s.load_commitments().unwrap()[0].status,
            CommitmentStatus::Dismissed
        );
    }
}
