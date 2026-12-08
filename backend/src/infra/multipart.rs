use crate::error::{ApiError, ApiResult};
use axum::extract::multipart::Field;

pub(crate) const MAX_SHORT_TEXT_FIELD_BYTES: usize = 64 * 1024;
pub(crate) const MAX_LONG_TEXT_FIELD_BYTES: usize = 256 * 1024;

/// Reads a multipart file field incrementally by chunks, rejecting oversized
/// payloads before buffering the entire file and avoiding intermediate
/// `Bytes -> Vec<u8>` copies.
pub(crate) async fn read_field_bytes_limited(
    field: &mut Field<'_>,
    max_bytes: usize,
    read_error: &str,
    empty_error: &str,
    too_large_error: &str,
) -> ApiResult<Vec<u8>> {
    let mut buffer = Vec::new();

    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|_| ApiError::BadRequest(read_error.to_owned()))?
    {
        if buffer.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ApiError::BadRequest(too_large_error.to_owned()));
        }

        buffer.extend_from_slice(&chunk);
    }

    if buffer.is_empty() {
        return Err(ApiError::BadRequest(empty_error.to_owned()));
    }

    Ok(buffer)
}

/// Reads a multipart UTF-8 text field incrementally by chunks up to `max_bytes`.
pub(crate) async fn read_field_text_limited(
    field: &mut Field<'_>,
    max_bytes: usize,
    error_message: &str,
) -> ApiResult<String> {
    let mut buffer = Vec::new();

    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|_| ApiError::BadRequest(error_message.to_owned()))?
    {
        if buffer.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ApiError::BadRequest(error_message.to_owned()));
        }

        buffer.extend_from_slice(&chunk);
    }

    String::from_utf8(buffer).map_err(|_| ApiError::BadRequest(error_message.to_owned()))
}

pub(crate) async fn read_short_text(
    field: &mut Field<'_>,
    error_message: &str,
) -> ApiResult<String> {
    read_field_text_limited(field, MAX_SHORT_TEXT_FIELD_BYTES, error_message).await
}

pub(crate) async fn read_long_text(
    field: &mut Field<'_>,
    error_message: &str,
) -> ApiResult<String> {
    read_field_text_limited(field, MAX_LONG_TEXT_FIELD_BYTES, error_message).await
}
