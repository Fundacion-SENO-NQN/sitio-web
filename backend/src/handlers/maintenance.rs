use crate::{
    AppState,
    error::api_error::{ApiError, ApiResult},
    services::{frontend_rebuild::RebuildRunOutcome, instagram::InstagramMaintenanceOutcome},
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, header::AUTHORIZATION},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(Serialize)]
pub struct MaintenanceRunResponse {
    pub frontend_rebuild: RebuildRunOutcome,
    pub instagram: InstagramMaintenanceOutcome,
}

pub async fn run_frontend_rebuild(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<RebuildRunOutcome>> {
    verify_maintenance_secret(&state, &headers)?;

    let outcome = state.frontend_rebuild.run_once().await.map_err(|error| {
        eprintln!("Internal frontend rebuild trigger failed: {error}");
        ApiError::ServiceUnavailable("No se pudo ejecutar la reconstrucción del frontend.".into())
    })?;

    Ok(Json(outcome))
}

pub async fn run_instagram_maintenance(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<InstagramMaintenanceOutcome>> {
    verify_maintenance_secret(&state, &headers)?;

    let outcome = state.instagram.run_maintenance(&state.db, &state.r2).await;

    Ok(Json(outcome))
}

pub async fn run_all_maintenance(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<MaintenanceRunResponse>> {
    verify_maintenance_secret(&state, &headers)?;

    let frontend_rebuild = state.frontend_rebuild.run_once().await.map_err(|error| {
        eprintln!("Internal frontend rebuild trigger failed: {error}");
        ApiError::ServiceUnavailable("No se pudo ejecutar la reconstrucción del frontend.".into())
    })?;

    let instagram = state.instagram.run_maintenance(&state.db, &state.r2).await;

    Ok(Json(MaintenanceRunResponse {
        frontend_rebuild,
        instagram,
    }))
}

fn verify_maintenance_secret(state: &AppState, headers: &HeaderMap) -> ApiResult<()> {
    let expected = state
        .internal_maintenance_secret
        .as_deref()
        .ok_or_else(|| {
            ApiError::ServiceUnavailable("El mantenimiento interno no está configurado.".into())
        })?;

    let provided = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(ApiError::Unauthorized)?;

    if !constant_time_secret_eq(provided, expected) {
        return Err(ApiError::Unauthorized);
    }

    Ok(())
}

/// Constant-time comparison via SHA-256 digests so neither secret length nor
/// matching prefix leaks through response timing.
fn constant_time_secret_eq(provided: &str, expected: &str) -> bool {
    let provided_hash = Sha256::digest(provided.as_bytes());
    let expected_hash = Sha256::digest(expected.as_bytes());
    let mut diff = 0u8;
    for (a, b) in provided_hash.iter().zip(expected_hash.iter()) {
        diff |= a ^ b;
    }
    diff == 0 && provided.len() == expected.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_secret_comparison_matches_exact_secret_only() {
        let secret = "super-secret-maintenance-token-32bytes-minimum";
        assert!(constant_time_secret_eq(secret, secret));
        assert!(!constant_time_secret_eq("wrong", secret));
        assert!(!constant_time_secret_eq("", secret));
        assert!(!constant_time_secret_eq(
            "super-secret-maintenance-token-32bytes-minimuX",
            secret
        ));
    }
}
