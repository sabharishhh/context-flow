//! Device-scoped auth (§2). A device registers once with a client-generated
//! UUID and gets an opaque bearer token. That token is what's rate-limited.
//!
//! MVP storage is in-memory: fine per §1's "no persistent storage" stance and
//! the no-accounts constraint. Tokens don't survive a restart — devices
//! re-register transparently, which is acceptable for MVP. A durable store is
//! a later concern, not an architecture change to this contract.

use std::collections::HashMap;
use std::sync::Mutex;

use uuid::Uuid;

#[derive(Default)]
pub struct AuthRegistry {
    // token -> device_id
    tokens: Mutex<HashMap<String, String>>,
}

impl AuthRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Issue a fresh opaque token for a device. Registering the same device
    /// again just mints a new token — no uniqueness constraint needed at MVP.
    pub fn register(&self, device_id: &str) -> String {
        let token = format!("dt_{}", Uuid::new_v4().simple());
        self.tokens
            .lock()
            .unwrap()
            .insert(token.clone(), device_id.to_string());
        token
    }

    /// Resolve a bearer token to its device_id, or None if unknown.
    pub fn device_for_token(&self, token: &str) -> Option<String> {
        self.tokens.lock().unwrap().get(token).cloned()
    }
}

/// Pull the bearer token out of an Authorization header value.
pub fn parse_bearer(header_value: &str) -> Option<&str> {
    header_value.strip_prefix("Bearer ").map(|s| s.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_then_resolve() {
        let reg = AuthRegistry::new();
        let token = reg.register("device-abc");
        assert_eq!(reg.device_for_token(&token).as_deref(), Some("device-abc"));
    }

    #[test]
    fn unknown_token_resolves_none() {
        let reg = AuthRegistry::new();
        assert!(reg.device_for_token("dt_nope").is_none());
    }

    #[test]
    fn parse_bearer_extracts_token() {
        assert_eq!(parse_bearer("Bearer dt_123"), Some("dt_123"));
        assert_eq!(parse_bearer("dt_123"), None);
    }
}
