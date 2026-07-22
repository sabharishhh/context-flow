//! Wire types — the server side of `backend-proxy-architecture.md §3`.
//! Byte-for-byte the same shapes the app builds against. If a field changes,
//! change the contract doc first, then both sides.

use serde::{Deserialize, Serialize};

// ---- POST /v1/register ----

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub device_id: String,
}

#[derive(Debug, Serialize)]
pub struct RegisterResponse {
    pub device_token: String,
}

// ---- POST /v1/extract ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelTier {
    Standard,
    Premium,
}

#[derive(Debug, Deserialize)]
pub struct ExtractRequest {
    pub workflow: String,
    pub input: ExtractInput,
    pub model_tier: ModelTier,
}

#[derive(Debug, Deserialize)]
pub struct ExtractInput {
    pub subject: String,
    pub body_snippet: String,
    pub received_at: String,
}

#[derive(Debug, Serialize)]
pub struct ExtractResponse {
    #[serde(rename = "match")]
    pub match_: bool,
    pub extraction: Option<Extraction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extraction {
    pub vendor: String,
    pub amount: f64,
    pub currency: String,
    pub billing_frequency: BillingFrequency,
    pub next_billing_date: Option<String>,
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

impl ExtractRequest {
    pub const WORKFLOW_SUBSCRIPTION: &'static str = "subscription_detection";
}
