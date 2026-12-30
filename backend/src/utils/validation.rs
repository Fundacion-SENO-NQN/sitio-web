use crate::error::{ApiError, ApiResult};
use std::collections::HashSet;

/// Trims leading and trailing Unicode whitespace from `value` in-place
/// without allocating a second `String` buffer.
pub fn trim_in_place(mut value: String) -> String {
    let trimmed_end_len = value.trim_end().len();
    value.truncate(trimmed_end_len);

    let leading_ws = value.len() - value.trim_start().len();
    if leading_ws > 0 {
        value.drain(..leading_ws);
    }

    value
}

pub fn validate_required_text(value: String, message: &str) -> ApiResult<String> {
    let trimmed = trim_in_place(value);

    if trimmed.is_empty() {
        return Err(ApiError::BadRequest(message.to_string()));
    }

    Ok(trimmed)
}

pub fn clean_required_text(value: Option<String>, message: &str) -> ApiResult<String> {
    match value {
        Some(value) => validate_required_text(value, message),
        None => Err(ApiError::BadRequest(message.to_string())),
    }
}

pub fn clean_required_text_max(
    value: Option<String>,
    required_message: &str,
    maximum_length: usize,
) -> ApiResult<String> {
    let value = clean_required_text(value, required_message)?;

    if value.chars().count() > maximum_length {
        return Err(ApiError::BadRequest(format!(
            "El campo no puede superar los {maximum_length} caracteres."
        )));
    }

    Ok(value)
}

pub fn clean_optional_text(
    value: Option<String>,
    empty_message: &str,
) -> ApiResult<Option<String>> {
    value
        .map(|value| validate_required_text(value, empty_message))
        .transpose()
}

pub fn clean_optional_text_max(
    value: Option<String>,
    empty_message: &str,
    maximum_length: usize,
) -> ApiResult<Option<String>> {
    let Some(value) = clean_optional_text(value, empty_message)? else {
        return Ok(None);
    };

    if value.chars().count() > maximum_length {
        return Err(ApiError::BadRequest(format!(
            "El campo no puede superar los {maximum_length} caracteres."
        )));
    }

    Ok(Some(value))
}

pub fn normalize_nullable(value: String) -> Option<String> {
    let trimmed = trim_in_place(value);

    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn validate_positive_id(id: i64, message: &str) -> ApiResult<()> {
    if id <= 0 {
        return Err(ApiError::BadRequest(message.to_string()));
    }

    Ok(())
}

pub fn validate_url(url: &str) -> ApiResult<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(ApiError::BadRequest(
            "La URL debe comenzar con http:// o https://.".into(),
        ));
    }

    Ok(())
}

pub fn validate_order_entries<I>(
    items: I,
    require_positive_id: bool,
    empty_message: &str,
    invalid_id_message: &str,
    duplicate_id_message: &str,
) -> ApiResult<()>
where
    I: IntoIterator<Item = (i64, i64)>,
{
    let mut ids = HashSet::new();
    let mut orders = HashSet::new();
    let mut count = 0usize;

    for (id, orden) in items {
        count += 1;

        if require_positive_id && id <= 0 {
            return Err(ApiError::BadRequest(invalid_id_message.to_string()));
        }

        if orden < 0 {
            return Err(ApiError::BadRequest(
                "El orden no puede ser negativo.".into(),
            ));
        }

        if !ids.insert(id) {
            return Err(ApiError::BadRequest(duplicate_id_message.to_string()));
        }

        if !orders.insert(orden) {
            return Err(ApiError::BadRequest("Orden duplicado.".into()));
        }
    }

    if count == 0 {
        return Err(ApiError::BadRequest(empty_message.to_string()));
    }

    Ok(())
}
