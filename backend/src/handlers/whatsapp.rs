use crate::state::AppState;
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use std::sync::Arc;
use tracing::{error, warn};

#[derive(Deserialize)]
pub(crate) struct WebhookQuery {
    #[serde(rename = "hub.mode")]
    pub(crate) mode: Option<String>,
    #[serde(rename = "hub.verify_token")]
    pub(crate) verify_token: Option<String>,
    #[serde(rename = "hub.challenge")]
    pub(crate) challenge: Option<String>,
}

pub(crate) async fn verify_webhook(
    State(state): State<Arc<AppState>>,
    Query(query): Query<WebhookQuery>,
) -> Result<String, StatusCode> {
    if let Some(challenge) = state.whatsapp.verify_subscription(
        query.mode.as_deref(),
        query.verify_token.as_deref(),
        query.challenge.as_deref(),
    ) {
        Ok(challenge)
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}

pub(crate) async fn receive_webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, StatusCode> {
    let signature = headers
        .get("x-hub-signature-256")
        .and_then(|h| h.to_str().ok());

    if !state.whatsapp.verify_signature(&body, signature) {
        warn!("WhatsApp webhook signature verification failed");
        return Err(StatusCode::UNAUTHORIZED);
    }

    if let Err(err) = state.whatsapp.process_webhook(&state.db, &body).await {
        error!(error = %err, "WhatsApp webhook processing error");
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    Ok(StatusCode::OK.into_response())
}
