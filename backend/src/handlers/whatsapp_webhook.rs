//! Public (no `AuthUser`) endpoints called by Meta. See
//! `services/whatsapp_webhook.rs` for the configuration.

use crate::state::AppState;
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use std::sync::Arc;
use tracing::warn;

#[derive(Deserialize)]
pub(crate) struct WebhookQuery {
    #[serde(rename = "hub.mode")]
    pub(crate) mode: Option<String>,
    #[serde(rename = "hub.verify_token")]
    pub(crate) verify_token: Option<String>,
    #[serde(rename = "hub.challenge")]
    pub(crate) challenge: Option<String>,
}

/// `GET`: Meta's verification handshake. Responds with the raw challenge as
/// `text/plain` (axum's `String` response), or `403`.
pub(crate) async fn verify_webhook(
    State(state): State<Arc<AppState>>,
    Query(query): Query<WebhookQuery>,
) -> Result<String, StatusCode> {
    state
        .whatsapp_webhook
        .verify_subscription(
            query.mode.as_deref(),
            query.verify_token.as_deref(),
            query.challenge.as_deref(),
        )
        .ok_or_else(|| {
            warn!("WhatsApp webhook verification rejected");
            StatusCode::FORBIDDEN
        })
}

/// `POST`: event receiver. Answers `200` right away; the event is processed
/// after the response so Meta never retries because of slow handling.
pub(crate) async fn receive_webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let signature = headers
        .get("x-hub-signature-256")
        .and_then(|value| value.to_str().ok());

    if !state.whatsapp_webhook.verify_signature(&body, signature) {
        warn!("WhatsApp webhook rejected: invalid or missing X-Hub-Signature-256");
        return StatusCode::UNAUTHORIZED;
    }

    let service = state.whatsapp_webhook.clone();
    state.background_tasks.spawn(async move {
        service.process_event(&body);
    });

    StatusCode::OK
}
