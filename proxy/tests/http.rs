//! HTTP-surface integration tests. A mock provider stands in for OpenAI so the
//! endpoints (auth, rate limit, register->extract flow, error mapping) are
//! tested deterministically without a network call.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;


// Re-expose the crate internals for testing by compiling them as a lib target
// is heavy; instead we reach in through a tiny shim module below.

#[path = "../src/auth.rs"]
mod auth;
#[path = "../src/config.rs"]
mod config;
#[path = "../src/contract.rs"]
mod contract;
#[path = "../src/handlers.rs"]
mod handlers;
#[path = "../src/provider.rs"]
mod provider;
#[path = "../src/ratelimit.rs"]
mod ratelimit;

use auth::AuthRegistry;
use contract::{Extraction, ExtractInput, ModelTier, BillingFrequency};
use handlers::{router, AppState};
use provider::{ModelProvider, ProviderError};
use ratelimit::RateLimiter;

// A provider that always "matches" with a canned extraction. No network.
struct MockProvider;
impl ModelProvider for MockProvider {
    fn extract(&self, _i: &ExtractInput, _t: ModelTier) -> Result<Option<Extraction>, ProviderError> {
        Ok(Some(Extraction {
            vendor: "Spotify".into(),
            amount: 11.99,
            currency: "USD".into(),
            billing_frequency: BillingFrequency::Monthly,
            next_billing_date: Some("2026-08-20".into()),
            confidence: 0.97,
        }))
    }
}

fn test_state(quota: u32) -> Arc<AppState> {
    Arc::new(AppState {
        auth: AuthRegistry::new(),
        rate: RateLimiter::new(quota, quota),
        provider: Arc::new(MockProvider),
    })
}

fn extract_body() -> String {
    serde_json::json!({
        "workflow": "subscription_detection",
        "input": { "subject": "receipt", "body_snippet": "charged $11.99", "received_at": "2026-07-20T09:00:00Z" },
        "model_tier": "standard"
    }).to_string()
}

async fn send(app: axum::Router, req: Request<Body>) -> (StatusCode, String) {
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

#[tokio::test]
async fn extract_without_token_is_401() {
    let app = router(test_state(10));
    let req = Request::builder()
        .method("POST").uri("/v1/extract")
        .header("content-type", "application/json")
        .body(Body::from(extract_body())).unwrap();
    let (status, _) = send(app, req).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn register_then_extract_succeeds() {
    let state = test_state(10);
    let app = router(state.clone());

    // register
    let req = Request::builder()
        .method("POST").uri("/v1/register")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"device_id":"dev-1"}"#)).unwrap();
    let (status, body) = send(app.clone(), req).await;
    assert_eq!(status, StatusCode::OK);
    let token = serde_json::from_str::<serde_json::Value>(&body).unwrap()["device_token"]
        .as_str().unwrap().to_string();

    // extract with the token
    let req = Request::builder()
        .method("POST").uri("/v1/extract")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(extract_body())).unwrap();
    let (status, body) = send(app, req).await;
    assert_eq!(status, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["match"], true);
    assert_eq!(v["extraction"]["vendor"], "Spotify");
}

#[tokio::test]
async fn rate_limit_returns_429_after_quota() {
    let state = test_state(1); // quota of 1
    let app = router(state.clone());
    let token = state.auth.register("dev-x");

    let make = || Request::builder()
        .method("POST").uri("/v1/extract")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(extract_body())).unwrap();

    let (s1, _) = send(app.clone(), make()).await;
    assert_eq!(s1, StatusCode::OK);
    let (s2, _) = send(app, make()).await;
    assert_eq!(s2, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn unsupported_workflow_is_400() {
    let state = test_state(10);
    let app = router(state.clone());
    let token = state.auth.register("dev-y");
    let body = serde_json::json!({
        "workflow": "something_else",
        "input": { "subject": "x", "body_snippet": "y", "received_at": "2026-07-20T09:00:00Z" },
        "model_tier": "standard"
    }).to_string();
    let req = Request::builder()
        .method("POST").uri("/v1/extract")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body)).unwrap();
    let (status, _) = send(app, req).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
