//! Runtime configuration, all env-driven. Nothing about the model provider is
//! hardcoded — endpoint and per-tier model IDs come from the environment, so
//! upgrading models or swapping providers is a config change, not a code
//! change.
//!
//! Provider: OpenAI Chat Completions (`/v1/chat/completions`), auth via
//! `Authorization: Bearer`. The proxy holds the key server-side; it never
//! reaches the device — the whole reason this proxy exists.

use std::env;

#[derive(Clone)]
pub struct Config {
    /// Upstream model API key. Lives here, server-side, never on the device.
    pub model_api_key: String,
    /// e.g. https://api.openai.com/v1/chat/completions
    pub model_endpoint: String,
    /// Model id for the standard tier (high daily quota).
    pub model_standard: String,
    /// Model id for the premium tier ("use a better model" toggle).
    pub model_premium: String,
    /// max_tokens for the extraction call — small; this is a single
    /// structured-object extraction, not a long generation.
    pub max_tokens: u32,
    /// Daily per-device quota, standard tier (§4 — a tuning number, not
    /// architecture).
    pub quota_standard: u32,
    /// Daily per-device quota, premium tier.
    pub quota_premium: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required env var: {0}")]
    Missing(String),
    #[error("invalid value for {0}: {1}")]
    Invalid(String, String),
}

fn required(key: &str) -> Result<String, ConfigError> {
    env::var(key).map_err(|_| ConfigError::Missing(key.to_string()))
}

fn with_default(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

fn parse_u32(key: &str, default: u32) -> Result<u32, ConfigError> {
    match env::var(key) {
        Ok(v) => v
            .parse()
            .map_err(|_| ConfigError::Invalid(key.to_string(), v)),
        Err(_) => Ok(default),
    }
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            model_api_key: required("MODEL_API_KEY")?,
            model_endpoint: with_default(
                "MODEL_ENDPOINT",
                "https://api.openai.com/v1/responses",
            ),
            // Tier mapping: standard = the high-quota mini, premium = full model.
            model_standard: with_default("MODEL_STANDARD", "gpt-5.4-mini"),
            model_premium: with_default("MODEL_PREMIUM", "gpt-5.4"),
            max_tokens: parse_u32("MODEL_MAX_TOKENS", 512)?,
            quota_standard: parse_u32("QUOTA_STANDARD", 500)?,
            quota_premium: parse_u32("QUOTA_PREMIUM", 100)?,
        })
    }
}

