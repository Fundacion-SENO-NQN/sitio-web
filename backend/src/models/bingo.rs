use crate::error::{ApiError, ApiResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone, Deserialize, Debug, sqlx::FromRow)]
pub(crate) struct Bingo {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) last_name: String,
    pub(crate) phone: String,
    pub(crate) neighborhood: Option<String>,
    pub(crate) collection_date: Option<String>,
    pub(crate) collection_locate: Option<String>,
    pub(crate) address: Option<String>,
    pub(crate) locality: Option<String>,
    pub(crate) start_month: i16,
    pub(crate) quote: i16,
    pub(crate) nro_bingo: i16,
    pub(crate) late_payment_notice: i16,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) seller: Option<String>,
    pub(crate) cancelled: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CreateBingo {
    pub(crate) name: String,
    pub(crate) last_name: String,
    pub(crate) phone: String,
    pub(crate) neighborhood: Option<String>,
    pub(crate) collection_date: Option<String>,
    pub(crate) collection_locate: Option<String>,
    pub(crate) address: Option<String>,
    pub(crate) locality: Option<String>,
    pub(crate) start_month: i16,
    pub(crate) quote: i16,
    pub(crate) nro_bingo: i16,
    pub(crate) late_payment_notice: i16,
    pub(crate) seller: Option<String>,
    pub(crate) cancelled: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct UpdateBingo {
    pub(crate) name: Option<String>,
    pub(crate) last_name: Option<String>,
    pub(crate) phone: Option<String>,
    pub(crate) neighborhood: Option<Option<String>>,
    pub(crate) collection_date: Option<Option<String>>,
    pub(crate) collection_locate: Option<Option<String>>,
    pub(crate) address: Option<Option<String>>,
    pub(crate) locality: Option<Option<String>>,
    pub(crate) start_month: Option<i16>,
    pub(crate) quote: Option<i16>,
    pub(crate) nro_bingo: Option<i16>,
    pub(crate) late_payment_notice: Option<i16>,
    pub(crate) seller: Option<Option<String>>,
    pub(crate) cancelled: Option<bool>,
}

impl UpdateBingo {
    pub(crate) fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.last_name.is_none()
            && self.phone.is_none()
            && self.neighborhood.is_none()
            && self.collection_date.is_none()
            && self.collection_locate.is_none()
            && self.address.is_none()
            && self.locality.is_none()
            && self.start_month.is_none()
            && self.quote.is_none()
            && self.nro_bingo.is_none()
            && self.late_payment_notice.is_none()
            && self.seller.is_none()
            && self.cancelled.is_none()
    }
}

pub(crate) fn parse_bool(raw: &str, error_message: &str) -> ApiResult<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(ApiError::BadRequest(error_message.to_owned())),
    }
}

pub(crate) fn parse_nro_bingo(raw: &str) -> ApiResult<i16> {
    let nro = parse_i16(raw, "Número de bingo inválido")?;

    if nro < 0 {
        return Err(ApiError::BadRequest(
            "El número de bingo no puede ser negativo".into(),
        ));
    }

    Ok(nro)
}

pub(crate) fn parse_start_month(raw: &str) -> ApiResult<i16> {
    let month = parse_i16(raw, "Mes de inicio inválido")?;

    if !(1..=16).contains(&month) {
        return Err(ApiError::BadRequest(
            "El mes de inicio debe estar entre 1 y 16".into(),
        ));
    }

    Ok(month)
}

pub(crate) fn parse_late_payment_notice(raw: &str) -> ApiResult<i16> {
    let notice = parse_i16(raw, "Aviso automático inválido")?;

    if !(0..=31).contains(&notice) {
        return Err(ApiError::BadRequest(
            "El aviso automático debe estar entre 0 y 31".into(),
        ));
    }

    Ok(notice)
}

/// Parses and validates the 2-byte quote bitmask.
/// Each of the 8 quotes uses 2 bits:
/// - `00`: unpaid
/// - `01`: paid with cash (E)
/// - `10`: paid by bank transfer (T)
/// - `11`: paid with unknown method (?)
pub(crate) fn parse_quotes(raw: &str) -> ApiResult<i16> {
    let parsed = raw
        .trim()
        .parse::<i32>()
        .map_err(|_| ApiError::BadRequest("Cuotas inválidas".into()))?;

    let bits: u16 = if (0..=i32::from(u16::MAX)).contains(&parsed) {
        parsed as u16
    } else if (i32::from(i16::MIN)..0).contains(&parsed) {
        (parsed as i16) as u16
    } else {
        return Err(ApiError::BadRequest(
            "El valor de las cuotas excede los 2 bytes".into(),
        ));
    };

    Ok(bits as i16)
}

fn parse_i16(raw: &str, error_message: &str) -> ApiResult<i16> {
    raw.trim()
        .parse::<i16>()
        .map_err(|_| ApiError::BadRequest(error_message.to_owned()))
}
