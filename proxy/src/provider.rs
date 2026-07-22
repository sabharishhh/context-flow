//! The model-provider layer. Owns the actual upstream call and the prompt
//! that turns a subject/snippet into the `Extraction` shape from §3.
//!
//! Uses OpenAI's Responses API (`/v1/responses`), not Chat Completions —
//! their current recommended endpoint for GPT-5-class models.
//!
//! Behind a trait so the HTTP handlers depend on the capability, not on
//! OpenAI specifically. The concrete impl uses `ureq` (blocking, rustls,
//! small dep tree) inside `spawn_blocking`, so it fits the async server
//! without dragging in a heavy async HTTP stack.

use serde::Deserialize;
use serde_json::json;

use crate::config::Config;
use crate::contract::{Extraction, ExtractInput, ModelTier};

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("upstream call failed: {0}")]
    Upstream(String),
    #[error("could not parse model output: {0}")]
    Parse(String),
}

/// The one capability the handlers need. `match` is signalled by `Ok(None)`.
pub trait ModelProvider: Send + Sync {
    /// Returns `Ok(Some(extraction))` on a match, `Ok(None)` when the email
    /// isn't a subscription/renewal, `Err` on an upstream/parse failure.
    fn extract(
        &self,
        input: &ExtractInput,
        tier: ModelTier,
    ) -> Result<Option<Extraction>, ProviderError>;
}

pub struct OpenAiProvider {
    cfg: Config,
}

impl OpenAiProvider {
    pub fn new(cfg: Config) -> Self {
        Self { cfg }
    }

    fn model_id(&self, tier: ModelTier) -> &str {
        match tier {
            ModelTier::Standard => &self.cfg.model_standard,
            ModelTier::Premium => &self.cfg.model_premium,
        }
    }
}

const SYSTEM_PROMPT: &str = "\
You extract recurring-charge details from a single email's subject and a short \
body snippet. Decide if the email is about a subscription, membership, or \
recurring/renewing charge. Respond ONLY with the structured object. If it is \
not such an email, set match=false and leave extraction null. Amounts are \
numeric (no currency symbol). Use ISO 4217 currency codes. billing_frequency \
is one of monthly, annual, weekly, unknown. next_billing_date is an ISO 8601 \
date or null. confidence is 0.0-1.0 reflecting how sure you are this is a real \
recurring charge with the stated details.";

/// JSON schema handed to Responses API structured outputs (`text.format`),
/// so the reply parses reliably instead of relying on the model to emit
/// clean JSON by luck.
fn response_format() -> serde_json::Value {
    json!({
        "type": "json_schema",
        "name": "subscription_extraction",
        "strict": true,
        "schema": {
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "match": { "type": "boolean" },
                "extraction": {
                    "type": ["object", "null"],
                    "additionalProperties": false,
                    "properties": {
                        "vendor": { "type": "string" },
                        "amount": { "type": "number" },
                        "currency": { "type": "string" },
                        "billing_frequency": {
                            "type": "string",
                            "enum": ["monthly", "annual", "weekly", "unknown"]
                        },
                        "next_billing_date": { "type": ["string", "null"] },
                        "confidence": { "type": "number" }
                    },
                    "required": [
                        "vendor", "amount", "currency",
                        "billing_frequency", "next_billing_date", "confidence"
                    ]
                }
            },
            "required": ["match", "extraction"]
        }
    })
}

// What the model returns (mirrors the schema above).
#[derive(Debug, Deserialize)]
struct ModelOutput {
    #[serde(rename = "match")]
    match_: bool,
    extraction: Option<Extraction>,
}

// ---- Responses API envelope (only the fields we read) ----

#[derive(Debug, Deserialize)]
struct ResponsesEnvelope {
    output: Vec<OutputItem>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum OutputItem {
    #[serde(rename = "message")]
    Message { content: Vec<ContentItem> },
    // Other item types (reasoning, function_call, ...) can appear; we skip
    // anything that isn't a message.
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum ContentItem {
    #[serde(rename = "output_text")]
    OutputText { text: String },
    #[serde(other)]
    Other,
}

impl ModelProvider for OpenAiProvider {
    fn extract(
        &self,
        input: &ExtractInput,
        tier: ModelTier,
    ) -> Result<Option<Extraction>, ProviderError> {
        let user_content = format!(
            "Subject: {}\nReceived: {}\nBody snippet:\n{}",
            input.subject, input.received_at, input.body_snippet
        );

        let body = json!({
            "model": self.model_id(tier),
            "instructions": SYSTEM_PROMPT,
            "input": user_content,
            "max_output_tokens": self.cfg.max_tokens,
            "text": { "format": response_format() }
        });

        let resp = ureq::post(&self.cfg.model_endpoint)
            .set("Authorization", &format!("Bearer {}", self.cfg.model_api_key))
            .set("Content-Type", "application/json")
            .send_json(body);

        let text = match resp {
            Ok(r) => r
                .into_string()
                .map_err(|e| ProviderError::Upstream(e.to_string()))?,
            Err(ureq::Error::Status(code, r)) => {
                let detail = r.into_string().unwrap_or_default();
                return Err(ProviderError::Upstream(format!("status {code}: {detail}")));
            }
            Err(e) => return Err(ProviderError::Upstream(e.to_string())),
        };

        let envelope: ResponsesEnvelope = serde_json::from_str(&text)
            .map_err(|e| ProviderError::Parse(format!("envelope: {e}; body was: {text}")))?;

        let content_text = envelope
            .output
            .into_iter()
            .find_map(|item| match item {
                OutputItem::Message { content } => content.into_iter().find_map(|c| match c {
                    ContentItem::OutputText { text } => Some(text),
                    ContentItem::Other => None,
                }),
                OutputItem::Other => None,
            })
            .ok_or_else(|| ProviderError::Parse("no output_text message in response".into()))?;

        let out: ModelOutput = serde_json::from_str(&content_text).map_err(|e| {
            ProviderError::Parse(format!("content: {e}; content was: {content_text}"))
        })?;

        if out.match_ {
            out.extraction
                .map(Some)
                .ok_or_else(|| ProviderError::Parse("match=true but extraction null".into()))
        } else {
            Ok(None)
        }
    }
}