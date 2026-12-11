use crate::{
    auth::password,
    config::read_clamped_usize_env,
    error::{ApiError, ApiResult},
    models::password_reset::{ForgotPassword, ResetPassword},
    repositories::password_reset as repository,
    state::AppState,
};
use argon2::password_hash::rand_core::{OsRng, RngCore};
use reqwest::Url;
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tracing::error;

pub(crate) const REQUEST_MESSAGE: &str = "Si los datos corresponden a una cuenta activa, recibirás un enlace en su correo. Revisá también la carpeta de spam.";
pub(crate) const INVALID_LINK: &str = "El enlace no es válido o venció. Solicitá uno nuevo.";

pub(crate) struct PasswordResetService {
    reset_url: Option<Url>,
    email_slots: Arc<Semaphore>,
    hash_slots: Arc<Semaphore>,
    requests: Mutex<VecDeque<Instant>>,
}

impl PasswordResetService {
    pub(crate) fn from_env() -> Result<Self, String> {
        let hash_concurrency = read_clamped_usize_env("ARGON2_MAX_CONCURRENCY", 2, 1, 4);
        Self::new_with_hash_concurrency(
            std::env::var("PASSWORD_RESET_URL").ok().as_deref(),
            hash_concurrency,
        )
    }

    #[cfg(test)]
    pub(crate) fn new(value: Option<&str>) -> Result<Self, String> {
        Self::new_with_hash_concurrency(value, 2)
    }

    fn new_with_hash_concurrency(
        value: Option<&str>,
        hash_concurrency: usize,
    ) -> Result<Self, String> {
        Ok(Self {
            reset_url: value.map(validate_url).transpose()?,
            email_slots: Arc::new(Semaphore::new(4)),
            hash_slots: Arc::new(Semaphore::new(hash_concurrency)),
            requests: Mutex::new(VecDeque::new()),
        })
    }

    pub(crate) fn configured(&self) -> bool {
        self.reset_url.is_some()
    }

    // Límite global acotado en memoria; el límite por cuenta vive en PostgreSQL.
    pub(crate) fn allow_request(&self) -> bool {
        let now = Instant::now();
        let Ok(mut requests) = self.requests.lock() else {
            return false;
        };
        while requests
            .front()
            .is_some_and(|time| now.duration_since(*time) >= Duration::from_secs(60))
        {
            requests.pop_front();
        }
        if requests.len() >= 30 {
            return false;
        }
        requests.push_back(now);
        true
    }

    pub(crate) fn email_slot(&self) -> Option<OwnedSemaphorePermit> {
        self.email_slots.clone().try_acquire_owned().ok()
    }

    pub(crate) fn hash_slot(&self) -> Option<OwnedSemaphorePermit> {
        self.hash_slots.clone().try_acquire_owned().ok()
    }

    pub(crate) async fn acquire_hash_slot(
        &self,
        timeout: Duration,
    ) -> Option<OwnedSemaphorePermit> {
        tokio::time::timeout(timeout, self.hash_slots.clone().acquire_owned())
            .await
            .ok()
            .and_then(Result::ok)
    }

    pub(crate) fn link(&self, token: &str) -> Option<String> {
        let mut url = self.reset_url.clone()?;
        // El fragmento no se envía a Cloudflare ni se incluye en el Referer.
        url.set_fragment(Some(&format!("token={token}")));
        Some(url.into())
    }
}

fn validate_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|_| "PASSWORD_RESET_URL no es una URL válida")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if (url.scheme() != "https" && !(url.scheme() == "http" && local))
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("PASSWORD_RESET_URL debe usar HTTPS (HTTP solo en localhost), sin credenciales, query ni fragmento".into());
    }
    Ok(url)
}

pub(crate) fn generate_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| "token generation")?;
    Ok(hex::encode(bytes))
}

pub(crate) fn token_hash(token: &str) -> Option<String> {
    if token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return None;
    }
    Some(hex::encode(Sha256::digest(token.as_bytes())))
}

pub(crate) fn request_recovery(state: Arc<AppState>, request: ForgotPassword) -> ApiResult<()> {
    if !state.password_reset.configured() {
        return Err(ApiError::ServiceUnavailable(
            "La recuperación no está disponible. Contactá al administrador.".into(),
        ));
    }

    let identifier = request.identifier.trim().to_owned();
    if identifier.is_empty() || identifier.len() > 254 {
        return Err(ApiError::BadRequest(
            "Ingresá tu usuario o correo electrónico.".into(),
        ));
    }

    if !state.password_reset.allow_request() {
        return Err(ApiError::TooManyRequests);
    }

    let permit = state.password_reset.email_slot().ok_or_else(|| {
        ApiError::ServiceUnavailable(
            "Hay varias solicitudes en curso. Volvé a intentar en un minuto.".into(),
        )
    })?;

    // Mismo estado y mensaje sin esperar búsquedas ni SMTP: no revela cuentas.
    let task_state = state.clone();
    state.background_tasks.spawn(async move {
        let _permit = permit;
        if let Err(stage) = send_recovery(&task_state, &identifier).await {
            // Solo etapas fijas, nunca correo, token, contraseña o respuestas SMTP.
            error!(
                stage,
                "Password recovery failed; check database migration and SMTP configuration"
            );
        }
    });

    Ok(())
}

pub(crate) async fn complete_reset(state: Arc<AppState>, request: ResetPassword) -> ApiResult<()> {
    if !state.password_reset.allow_request() {
        return Err(ApiError::TooManyRequests);
    }

    let hash =
        token_hash(&request.token).ok_or_else(|| ApiError::BadRequest(INVALID_LINK.into()))?;
    password::validate_password(&request.password)?;

    if request.password != request.password_confirmation {
        return Err(ApiError::BadRequest("Las contraseñas no coinciden.".into()));
    }

    if !repository::is_valid(&state.db, &hash).await? {
        return Err(ApiError::BadRequest(INVALID_LINK.into()));
    }

    let permit = state.password_reset.hash_slot().ok_or_else(|| {
        ApiError::ServiceUnavailable(
            "Hay varias solicitudes en curso. Volvé a intentar en un minuto.".into(),
        )
    })?;
    let password_hash = password::hash_password_with_permit(permit, request.password).await?;

    let account = repository::complete(&state.db, &hash, &password_hash)
        .await?
        .ok_or_else(|| ApiError::BadRequest(INVALID_LINK.into()))?;

    // Una falla de la notificación no revierte el cambio ya confirmado.
    if let Some(email_permit) = state.password_reset.email_slot() {
        let task_state = state.clone();
        state.background_tasks.spawn(async move {
            let _permit = email_permit;
            if task_state
                .email
                .send_password_changed(&account.email)
                .await
                .is_err()
            {
                error!("Password changed notification could not be delivered");
            }
        });
    }

    Ok(())
}

async fn send_recovery(state: &AppState, identifier: &str) -> Result<(), String> {
    let Some(id) = repository::find_account(&state.db, identifier)
        .await
        .map_err(|_| "account lookup")?
    else {
        return Ok(());
    };
    let token = generate_token()?;
    let hash = token_hash(&token).ok_or("token generation")?;
    let Some(account) = repository::issue(&state.db, id, &hash)
        .await
        .map_err(|_| "token storage")?
    else {
        return Ok(());
    };
    let link = state.password_reset.link(&token).ok_or("reset URL")?;
    if state
        .email
        .send_password_reset(&account.email, &link)
        .await
        .is_err()
    {
        let _ = repository::invalidate(&state.db, &hash).await;
        return Err("email delivery".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_tokens_are_hashed_and_malformed_tokens_are_rejected() {
        let first = generate_token().unwrap();
        assert_ne!(first, generate_token().unwrap());
        assert_eq!(first.len(), 64);
        assert_ne!(first, token_hash(&first).unwrap());
        assert!(token_hash("invalid").is_none());
        assert!(token_hash(&"x".repeat(64)).is_none());
    }

    #[test]
    fn reset_url_requires_trusted_scheme_and_places_token_in_fragment() {
        let service =
            PasswordResetService::new(Some("https://fundacionseno.org/login/restablecer/"))
                .unwrap();
        let token = generate_token().unwrap();
        let url = Url::parse(&service.link(&token).unwrap()).unwrap();
        assert_eq!(url.fragment().unwrap(), format!("token={token}"));
        assert!(url.query().is_none());
        for bad in [
            "http://example.org/reset",
            "https://user:pass@example.org/reset",
            "https://example.org/?x=1",
            "https://example.org/#x",
            "javascript:alert(1)",
        ] {
            assert!(PasswordResetService::new(Some(bad)).is_err());
        }
        assert!(
            PasswordResetService::new(Some("http://localhost:4321/login/restablecer/")).is_ok()
        );
        assert!(!PasswordResetService::new(None).unwrap().configured());
    }

    #[test]
    fn public_requests_and_background_jobs_are_bounded() {
        let service = PasswordResetService::new(None).unwrap();
        for _ in 0..30 {
            assert!(service.allow_request());
        }
        assert!(!service.allow_request());
        let permits: Vec<_> = (0..4).map(|_| service.email_slot().unwrap()).collect();
        assert!(service.email_slot().is_none());
        drop(permits);
        assert!(service.email_slot().is_some());
    }
}
