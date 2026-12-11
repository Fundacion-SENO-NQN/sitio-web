use crate::{
    auth::password,
    error::{ApiError, ApiResult},
    models::{
        auth::AuthUserData,
        profile::{
            ProfileUpdated, UpdatePassword, UpdateProfile, validate_current_password,
            validate_profile_settings,
        },
        user::{User, UserResponse},
    },
    repositories,
    state::AppState,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tracing::error;

#[derive(Default)]
pub(crate) struct ProfileService {
    attempts: Mutex<HashMap<i64, (Instant, u8)>>,
}

impl ProfileService {
    // Authenticated password checks: 5 attempts/minute/account/process.
    // Expired entries and a hard cap keep memory bounded.
    pub(crate) fn allow_change(&self, user_id: i64) -> bool {
        let now = Instant::now();
        let Ok(mut attempts) = self.attempts.lock() else {
            return false;
        };
        attempts.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(60));
        if attempts.len() >= 4096 && !attempts.contains_key(&user_id) {
            return false;
        }
        let (_, count) = attempts.entry(user_id).or_insert((now, 0));
        if *count >= 5 {
            return false;
        }
        *count += 1;
        true
    }
}

pub(crate) async fn get_profile(
    state: &AppState,
    session: &AuthUserData,
) -> ApiResult<UserResponse> {
    Ok(current_user(state, session).await?.into())
}

pub(crate) async fn get_settings(
    state: &AppState,
    session: &AuthUserData,
) -> ApiResult<serde_json::Value> {
    let current = current_user(state, session).await?;
    repositories::profile::get_settings(&state.db, &current).await
}

pub(crate) async fn update_settings(
    state: &AppState,
    session: &AuthUserData,
    request: serde_json::Value,
) -> ApiResult<serde_json::Value> {
    let validated = validate_profile_settings(request)?;
    let current = current_user(state, session).await?;
    repositories::profile::update_settings(&state.db, &current, &validated).await
}

pub(crate) async fn update_profile(
    state: &AppState,
    session: &AuthUserData,
    request: UpdateProfile,
) -> ApiResult<ProfileUpdated> {
    let request = request.normalize_and_validate()?;
    let current = current_user(state, session).await?;
    verify_current(state, &current, request.current_password.clone(), None).await?;
    let updated = repositories::profile::update(&state.db, &current, &request).await?;
    Ok(ProfileUpdated {
        reauthenticate: updated.auth_version != current.auth_version,
        user: updated.into(),
    })
}

pub(crate) async fn change_password(
    state: Arc<AppState>,
    session: &AuthUserData,
    request: UpdatePassword,
) -> ApiResult<()> {
    validate_current_password(&request.current_password)?;
    password::validate_password(&request.password)?;
    if request.password != request.password_confirmation {
        return Err(ApiError::BadRequest("Las contraseñas no coinciden.".into()));
    }

    let current = current_user(&state, session).await?;
    let new_hash = verify_current(
        &state,
        &current,
        request.current_password,
        Some(request.password),
    )
    .await?
    .ok_or(ApiError::InternalServerError)?;

    repositories::profile::change_password(&state.db, &current, &new_hash).await?;

    // Delivery is best effort and never changes the result of a confirmed update.
    if let Some(permit) = state.password_reset.email_slot() {
        let task_state = state.clone();
        state.background_tasks.spawn(async move {
            let _permit = permit;
            if task_state
                .email
                .send_password_changed(&current.email)
                .await
                .is_err()
            {
                error!("Profile password change notification could not be delivered");
            }
        });
    }

    Ok(())
}

async fn current_user(state: &AppState, session: &AuthUserData) -> ApiResult<User> {
    let user = repositories::user::get_by_id(&state.db, session.id)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    if !user.active || user.auth_version != session.auth_version {
        return Err(ApiError::Unauthorized);
    }
    Ok(user)
}

async fn verify_current(
    state: &AppState,
    user: &User,
    current: String,
    new: Option<String>,
) -> ApiResult<Option<String>> {
    if !state.profile.allow_change(user.id) {
        return Err(ApiError::TooManyRequests);
    }
    let permit = state.password_reset.hash_slot().ok_or_else(|| {
        ApiError::ServiceUnavailable(
            "Hay varias solicitudes en curso. Volvé a intentar en un momento.".into(),
        )
    })?;
    let hash = user.password_hash.clone();
    password::run_with_permit(permit, move || {
        if !password::verify_password(&current, &hash) {
            return Err(ApiError::BadRequest(
                "La contraseña actual no es correcta.".into(),
            ));
        }
        match new {
            Some(value) if value == current => Err(ApiError::BadRequest(
                "La nueva contraseña debe ser diferente a la actual.".into(),
            )),
            Some(value) => Ok(Some(password::hash_password(&value)?)),
            None => Ok(None),
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_attempts_are_limited_per_account() {
        let limiter = ProfileService::default();
        for _ in 0..5 {
            assert!(limiter.allow_change(1));
        }
        assert!(!limiter.allow_change(1));
        assert!(limiter.allow_change(2));
        limiter.attempts.lock().unwrap().get_mut(&1).unwrap().0 -= Duration::from_secs(61);
        assert!(limiter.allow_change(1));
    }
}
