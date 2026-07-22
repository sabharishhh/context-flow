//! HTTP surface: `/v1/register` and `/v1/extract`, per §2-3. Handlers own the
//! auth check, the rate-limit check, and dispatching to the model provider.
//! The provider call is blocking (ureq), so it runs in `spawn_blocking` to
//! avoid stalling the async runtime.

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
    Json, Router,
};

use crate::auth::{parse_bearer, AuthRegistry};
use crate::contract::{
    ExtractRequest, ExtractResponse, RegisterRequest, RegisterResponse,
};
use crate::provider::{ModelProvider, ProviderError};
use crate::ratelimit::{RateDecision, RateLimiter};

pub struct AppState {
    pub auth: AuthRegistry,
    pub rate: RateLimiter,
    pub provider: Arc<dyn ModelProvider>,
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/v1/register", post(register))
        .route("/v1/extract", post(extract))
        .with_state(state)
}

async fn register(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RegisterRequest>,
) -> impl IntoResponse {
    let token = state.auth.register(&req.device_id);
    (StatusCode::OK, Json(RegisterResponse { device_token: token }))
}

async fn extract(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ExtractRequest>,
) -> impl IntoResponse {
    // 1. Auth: resolve bearer token -> device_id, else 401.
    let device_id = match auth_device(&state, &headers) {
        Some(d) => d,
        None => return StatusCode::UNAUTHORIZED.into_response(),
    };

    // Only the one workflow exists at MVP; anything else is a bad request.
    if req.workflow != ExtractRequest::WORKFLOW_SUBSCRIPTION {
        return (StatusCode::BAD_REQUEST, "unsupported workflow").into_response();
    }

    // 2. Rate limit (check-and-increment) for this device+tier, else 429.
    if state.rate.check(&device_id, req.model_tier) == RateDecision::Exceeded {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }

    // 3. Dispatch to the provider on a blocking thread (ureq is blocking).
    let provider = state.provider.clone();
    let input = req.input;
    let tier = req.model_tier;
    let result = tokio::task::spawn_blocking(move || provider.extract(&input, tier)).await;

    match result {
        Ok(Ok(extraction)) => {
            let body = ExtractResponse {
                match_: extraction.is_some(),
                extraction,
            };
            (StatusCode::OK, Json(body)).into_response()
        }
        // Upstream/parse failure -> 500 (per §3 error table). Logged so the
        // actual cause is visible server-side; the client only ever sees a
        // bare 500, per the contract — no internal detail leaks to the app.
        Ok(Err(e @ ProviderError::Upstream(_))) | Ok(Err(e @ ProviderError::Parse(_))) => {
            tracing::error!("provider error: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        Err(join_err) => {
            tracing::error!("spawn_blocking join failure: {join_err}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

fn auth_device(state: &AppState, headers: &HeaderMap) -> Option<String> {
    let auth_header = headers.get("authorization")?.to_str().ok()?;
    let token = parse_bearer(auth_header)?;
    state.auth.device_for_token(token)
}
