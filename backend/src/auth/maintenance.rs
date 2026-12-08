use crate::{
    error::{ApiError, ApiResult},
    state::AppState,
};
use axum::http::{HeaderMap, header::AUTHORIZATION};
use sha2::{Digest, Sha256};

pub(crate) fn verify_maintenance_secret(state: &AppState, headers: &HeaderMap) -> ApiResult<()> {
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
pub(crate) fn constant_time_secret_eq(provided: &str, expected: &str) -> bool {
    let provided_hash = Sha256::digest(provided.as_bytes());
    let expected_hash = Sha256::digest(expected.as_bytes());
    let mut diff = 0u8;
    for (a, b) in provided_hash.iter().zip(expected_hash.iter()) {
        diff |= a ^ b;
    }
    diff == 0 && provided.len() == expected.len()
}
