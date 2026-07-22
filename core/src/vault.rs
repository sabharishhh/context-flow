//! The vault model, scoped to Workflow #1 only.
//!
//! Per `workflow-1-architecture.md §2`, only `RecurringCommitment` exists at
//! MVP. It lives under the "recurring patterns" memory type. The other three
//! memory types (identity/preferences, projects, decisions) are NOT stubbed
//! out here — a later workflow populates them. We name the enum so the shape is
//! visible, but we build no fields for the empty types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::contract::{BillingFrequency, Extraction};

/// The four memory types from the full vault schema. Only `RecurringPatterns`
/// carries data at MVP. Listed so the boundary is explicit, not to pre-build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryType {
    IdentityPreferences,
    Projects,
    Decisions,
    RecurringPatterns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitmentStatus {
    /// High-confidence auto-write, or user-confirmed. Counts toward totals.
    Confirmed,
    /// Below the confidence gate — waiting on one-tap user approval.
    PendingReview,
    /// User said "not a subscription."
    Dismissed,
}

/// A detected recurring charge. `amount` is stored in **minor units**
/// (e.g. cents) to avoid floating-point money drift; the wire type is a JSON
/// number and is converted at this boundary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurringCommitment {
    pub id: Uuid,
    pub vendor: String,
    pub amount_minor: i64,
    pub currency: String,
    pub billing_frequency: BillingFrequency,
    pub next_billing_date: Option<String>, // ISO 8601 date
    /// Reference only — never the email content itself.
    pub source_email_id: String,
    pub confidence: f64,
    pub status: CommitmentStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl RecurringCommitment {
    /// Human-facing amount, e.g. 11.99. Assumes 2-decimal currencies for MVP;
    /// zero-decimal currencies (JPY etc.) are a documented follow-up.
    pub fn amount_display(&self) -> f64 {
        self.amount_minor as f64 / 100.0
    }
}

/// The gate that decides auto-write vs. surface-for-approval.
/// Default 0.85. The exact number is a tuning decision, not architecture —
/// keep it in one place so it's easy to move.
pub const DEFAULT_CONFIDENCE_GATE: f64 = 0.85;

/// Turn a proxy `Extraction` into a vault record, applying the confidence gate.
/// `source_email_id` is the app-local reference the app assigns on receipt.
pub fn commitment_from_extraction(
    ext: &Extraction,
    source_email_id: impl Into<String>,
    gate: f64,
) -> RecurringCommitment {
    let now = Utc::now();
    let status = if ext.confidence >= gate {
        CommitmentStatus::Confirmed
    } else {
        CommitmentStatus::PendingReview
    };
    RecurringCommitment {
        id: Uuid::new_v4(),
        vendor: ext.vendor.clone(),
        amount_minor: (ext.amount * 100.0).round() as i64,
        currency: ext.currency.clone(),
        billing_frequency: ext.billing_frequency,
        next_billing_date: ext.next_billing_date.clone(),
        source_email_id: source_email_id.into(),
        confidence: ext.confidence,
        status,
        created_at: now,
        updated_at: now,
    }
}

/// Confirmed monthly-equivalent total across a set, in minor units.
/// Annual/weekly are normalized to monthly so the summary card is comparable.
pub fn monthly_confirmed_total_minor(items: &[RecurringCommitment]) -> i64 {
    items
        .iter()
        .filter(|c| c.status == CommitmentStatus::Confirmed)
        .map(|c| match c.billing_frequency {
            BillingFrequency::Monthly => c.amount_minor,
            BillingFrequency::Annual => c.amount_minor / 12,
            BillingFrequency::Weekly => c.amount_minor * 52 / 12,
            BillingFrequency::Unknown => c.amount_minor, // treated as monthly
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ext(conf: f64) -> Extraction {
        Extraction {
            vendor: "Adobe".into(),
            amount: 54.99,
            currency: "USD".into(),
            billing_frequency: BillingFrequency::Monthly,
            next_billing_date: Some("2026-08-01".into()),
            confidence: conf,
        }
    }

    #[test]
    fn high_confidence_auto_confirms() {
        let c = commitment_from_extraction(&ext(0.96), "email_1", DEFAULT_CONFIDENCE_GATE);
        assert_eq!(c.status, CommitmentStatus::Confirmed);
        assert_eq!(c.amount_minor, 5499);
        assert!((c.amount_display() - 54.99).abs() < 1e-9);
    }

    #[test]
    fn low_confidence_needs_review() {
        let c = commitment_from_extraction(&ext(0.71), "email_2", DEFAULT_CONFIDENCE_GATE);
        assert_eq!(c.status, CommitmentStatus::PendingReview);
    }

    #[test]
    fn monthly_total_normalizes_frequencies() {
        let mut monthly =
            commitment_from_extraction(&ext(0.99), "e1", DEFAULT_CONFIDENCE_GATE);
        monthly.amount_minor = 1000; // $10/mo
        monthly.billing_frequency = BillingFrequency::Monthly;

        let mut annual =
            commitment_from_extraction(&ext(0.99), "e2", DEFAULT_CONFIDENCE_GATE);
        annual.amount_minor = 12000; // $120/yr -> $10/mo
        annual.billing_frequency = BillingFrequency::Annual;

        let total = monthly_confirmed_total_minor(&[monthly, annual]);
        assert_eq!(total, 2000); // $20/mo
    }
}
