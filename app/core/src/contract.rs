//! Wire types for the backend proxy contract.
//!
//! This is a 1:1 mirror of `backend-proxy-architecture.md §3`. It is the ONLY
//! thing the app side needs to know about the proxy. The proxy's internals
//! (hosting, model provider, token issuance) are deliberately invisible here.
//!
//! If a field changes, change it in the contract doc first, then here — and the
//! backend chat mirrors it on its side. Do not add fields the doc doesn't have.

use serde::{Deserialize, Serialize};

/// Which capability tier a call routes to. `premium` is where the
/// "use a better model for this" toggle points. Payment collection is out of
/// scope for the MVP proxy — the flag exists, charging does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelTier {
    Standard,
    Premium,
}

impl Default for ModelTier {
    fn default() -> Self {
        ModelTier::Standard
    }
}

// ---- POST /v1/register ----

#[derive(Debug, Clone, Serialize)]
pub struct RegisterRequest {
    /// Client-generated UUID, created once on first launch and stored locally.
    pub device_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterResponse {
    /// Opaque bearer token. On device this is stored in the Android Keystore.
    pub device_token: String,
}

// ---- POST /v1/extract ----

#[derive(Debug, Clone, Serialize)]
pub struct ExtractRequest {
    /// Only value for the MVP: `"subscription_detection"`.
    pub workflow: String,
    pub input: ExtractInput,
    pub model_tier: ModelTier,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExtractInput {
    pub subject: String,
    /// Pre-filtered locally — never the full email body (see prefilter.rs).
    pub body_snippet: String,
    /// ISO 8601 timestamp.
    pub received_at: String,
}

impl ExtractRequest {
    pub const WORKFLOW_SUBSCRIPTION: &'static str = "subscription_detection";

    pub fn subscription(input: ExtractInput, tier: ModelTier) -> Self {
        Self {
            workflow: Self::WORKFLOW_SUBSCRIPTION.to_string(),
            input,
            model_tier: tier,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtractResponse {
    pub match_: MatchFlag,
    /// `None` when `match` is false.
    pub extraction: Option<Extraction>,
}

// `match` is a Rust keyword, so we alias the JSON field explicitly.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(transparent)]
pub struct MatchFlag(pub bool);

// Custom Deserialize wiring so the struct field can be `match_` while the JSON
// key stays `match`, exactly as the contract specifies.
impl<'de> Deserialize<'de> for ExtractResponse {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(rename = "match")]
            match_: bool,
            extraction: Option<Extraction>,
        }
        let raw = Raw::deserialize(deserializer)?;
        Ok(ExtractResponse {
            match_: MatchFlag(raw.match_),
            extraction: raw.extraction,
        })
    }
}

/// The extracted subscription. Mirrors `RecurringCommitment` MINUS the
/// app-local fields (`id`, `source_email_id`, `status`, timestamps) — the app
/// assigns those itself on receipt.
#[derive(Debug, Clone, Deserialize)]
pub struct Extraction {
    pub vendor: String,
    /// JSON `number`. Converted to minor units at the vault boundary.
    pub amount: f64,
    pub currency: String,
    pub billing_frequency: BillingFrequency,
    /// ISO 8601 date, or null.
    pub next_billing_date: Option<String>,
    /// 0.0–1.0.
    pub confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BillingFrequency {
    Monthly,
    Annual,
    Weekly,
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_request_serializes_to_contract_shape() {
        let req = ExtractRequest::subscription(
            ExtractInput {
                subject: "Your receipt from Spotify".into(),
                body_snippet: "You were charged $11.99".into(),
                received_at: "2026-07-20T09:00:00Z".into(),
            },
            ModelTier::Standard,
        );
        let v: serde_json::Value = serde_json::to_value(&req).unwrap();
        assert_eq!(v["workflow"], "subscription_detection");
        assert_eq!(v["model_tier"], "standard");
        assert_eq!(v["input"]["subject"], "Your receipt from Spotify");
    }

    #[test]
    fn extract_response_match_true_parses() {
        let json = r#"{
            "match": true,
            "extraction": {
                "vendor": "Spotify",
                "amount": 11.99,
                "currency": "USD",
                "billing_frequency": "monthly",
                "next_billing_date": "2026-08-20",
                "confidence": 0.98
            }
        }"#;
        let r: ExtractResponse = serde_json::from_str(json).unwrap();
        assert!(r.match_.0);
        let e = r.extraction.unwrap();
        assert_eq!(e.vendor, "Spotify");
        assert_eq!(e.billing_frequency, BillingFrequency::Monthly);
        assert!((e.confidence - 0.98).abs() < 1e-9);
    }

    #[test]
    fn extract_response_no_match_parses_null_extraction() {
        let json = r#"{ "match": false, "extraction": null }"#;
        let r: ExtractResponse = serde_json::from_str(json).unwrap();
        assert!(!r.match_.0);
        assert!(r.extraction.is_none());
    }

    #[test]
    fn register_response_parses() {
        let r: RegisterResponse =
            serde_json::from_str(r#"{"device_token":"tok_abc"}"#).unwrap();
        assert_eq!(r.device_token, "tok_abc");
    }
}
