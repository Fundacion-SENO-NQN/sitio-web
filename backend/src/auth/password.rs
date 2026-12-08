use crate::error::{ApiError, ApiResult};
use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use tokio::sync::OwnedSemaphorePermit;

pub(crate) fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);

    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string();

    Ok(hash)
}

pub(crate) fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };

    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub(crate) fn validate_password(password: &str) -> ApiResult<()> {
    let length = password.chars().count();
    if length < 8 {
        return Err(ApiError::BadRequest(
            "La contraseña debe de contener al menos 8 caracteres.".into(),
        ));
    }

    if length > 128 {
        return Err(ApiError::BadRequest("La contraseña es muy larga.".into()));
    }

    Ok(())
}

/// Runs a CPU-bound password operation on Tokio's blocking pool while holding
/// an Argon2 concurrency permit.
pub(crate) async fn run_with_permit<T, F>(permit: OwnedSemaphorePermit, task: F) -> ApiResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> ApiResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        task()
    })
    .await
    .map_err(|_| ApiError::InternalServerError)?
}

pub(crate) async fn hash_password_with_permit(
    permit: OwnedSemaphorePermit,
    password: String,
) -> ApiResult<String> {
    run_with_permit(permit, move || Ok(hash_password(&password)?)).await
}

pub(crate) async fn verify_password_with_permit(
    permit: OwnedSemaphorePermit,
    password: String,
    stored_hash: String,
) -> ApiResult<bool> {
    run_with_permit(permit, move || Ok(verify_password(&password, &stored_hash))).await
}
