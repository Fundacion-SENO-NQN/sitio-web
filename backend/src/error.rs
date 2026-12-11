use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;
use tracing::error;

#[derive(Serialize)]
pub(crate) struct ErrorResponse {
    pub(crate) error: String,
}

#[derive(Debug, Error)]
pub(crate) enum ApiError {
    #[error("Unauthorized")]
    Unauthorized,
    #[error("Forbidden")]
    Forbidden,
    #[error("Resource not found")]
    NotFound,
    #[error("Bad request: {0}")]
    BadRequest(String),
    #[error("Conflict: {0}")]
    Conflict(String),
    #[error("Internal server error")]
    InternalServerError,
    #[error("Service unavailable: {0}")]
    ServiceUnavailable(String),
    #[error("Too many requests")]
    TooManyRequests,
}

pub(crate) type ApiResult<T> = Result<T, ApiError>;

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            ApiError::TooManyRequests => (
                StatusCode::TOO_MANY_REQUESTS,
                "Se recibieron muchas solicitudes. Esperá un minuto y volvé a intentar.".into(),
            ),
            ApiError::Unauthorized => (StatusCode::UNAUTHORIZED, "No autorizad@".into()),
            ApiError::Forbidden => (StatusCode::FORBIDDEN, "Prohibid@".into()),
            ApiError::NotFound => (StatusCode::NOT_FOUND, "No encontrad@".into()),
            ApiError::BadRequest(message) => (StatusCode::BAD_REQUEST, message),
            ApiError::Conflict(message) => (StatusCode::CONFLICT, message),
            ApiError::InternalServerError => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Error interno del servidor".into(),
            ),
            ApiError::ServiceUnavailable(message) => (StatusCode::SERVICE_UNAVAILABLE, message),
        };

        (status, Json(ErrorResponse { error: message })).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        error!(error = %err, "Database error");
        ApiError::InternalServerError
    }
}

impl From<crate::repositories::base::ErrorConsulta> for ApiError {
    fn from(err: crate::repositories::base::ErrorConsulta) -> Self {
        error!(error = %err, "Repository query builder error");
        ApiError::InternalServerError
    }
}

impl From<argon2::password_hash::Error> for ApiError {
    fn from(err: argon2::password_hash::Error) -> Self {
        error!(error = %err, "Password hashing error");
        ApiError::InternalServerError
    }
}

impl From<jsonwebtoken::errors::Error> for ApiError {
    fn from(_: jsonwebtoken::errors::Error) -> Self {
        ApiError::Unauthorized
    }
}
