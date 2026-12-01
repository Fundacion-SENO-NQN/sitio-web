use crate::error::api_error::{ApiError, ApiResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::fmt;

pub const DEFAULT_HISTORY_LIMIT: i64 = 30;
pub const MAX_HISTORY_LIMIT: i64 = 100;
pub const MAX_HISTORY_SEARCH_LEN: usize = 200;

/* ==========================================================
   HTTP METHOD
========================================================== */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryMethod {
    Post,
    Patch,
    Put,
    Delete,
}

impl HistoryMethod {
    pub const fn as_str(self) -> &'static str {
        match self {
            HistoryMethod::Post => "POST",
            HistoryMethod::Patch => "PATCH",
            HistoryMethod::Put => "PUT",
            HistoryMethod::Delete => "DELETE",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "POST" => Some(HistoryMethod::Post),
            "PATCH" => Some(HistoryMethod::Patch),
            "PUT" => Some(HistoryMethod::Put),
            "DELETE" => Some(HistoryMethod::Delete),
            _ => None,
        }
    }
}

impl fmt::Display for HistoryMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/* ==========================================================
   API MODELS
========================================================== */

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub user_name: String,
    pub user_last_name: String,
    pub service_id: i64,
    pub service_name: String,
    pub service_titulo: String,
    pub method: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize)]
pub struct HistoryQuery {
    pub service: Option<String>,
    pub method: Option<String>,
    pub user_id: Option<i64>,
    pub search: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedHistoryFilter {
    pub method: Option<HistoryMethod>,
    pub user_id: Option<i64>,
    pub search_pattern: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

impl ValidatedHistoryFilter {
    pub fn from_query(query: &HistoryQuery) -> ApiResult<Self> {
        let method = match query.method.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(raw) => Some(HistoryMethod::parse(raw).ok_or_else(|| {
                ApiError::BadRequest(
                    "El método de filtro debe ser POST, PATCH, PUT o DELETE.".into(),
                )
            })?),
        };

        let user_id = match query.user_id {
            None => None,
            Some(id) if id > 0 => Some(id),
            Some(_) => {
                return Err(ApiError::BadRequest(
                    "El identificador de usuario no es válido.".into(),
                ));
            }
        };

        let search_pattern = match query.search.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(raw) => {
                if raw.chars().count() > MAX_HISTORY_SEARCH_LEN {
                    return Err(ApiError::BadRequest(format!(
                        "La búsqueda no puede superar los {MAX_HISTORY_SEARCH_LEN} caracteres."
                    )));
                }

                Some(format!("%{}%", escape_ilike_pattern(raw)))
            }
        };

        let limit = match query.limit {
            None => DEFAULT_HISTORY_LIMIT,
            Some(value) if value <= 0 => {
                return Err(ApiError::BadRequest(
                    "El límite debe ser mayor que cero.".into(),
                ));
            }
            Some(value) => value.min(MAX_HISTORY_LIMIT),
        };

        let offset = match query.offset {
            None => 0,
            Some(value) if value < 0 => {
                return Err(ApiError::BadRequest(
                    "El desplazamiento no puede ser negativo.".into(),
                ));
            }
            Some(value) => value,
        };

        Ok(Self {
            method,
            user_id,
            search_pattern,
            limit,
            offset,
        })
    }
}

#[derive(Debug, Serialize)]
pub struct HistoryPageResponse {
    pub items: Vec<HistoryEntry>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}

/* ==========================================================
   SNAPSHOT HELPERS
========================================================== */

#[derive(Debug, Clone, Serialize)]
pub struct OrderSnapshotItem {
    pub id: i64,
    pub label: String,
    pub orden: i64,
}

pub fn to_json<T: Serialize>(value: &T) -> Option<Value> {
    serde_json::to_value(value).ok()
}

pub fn to_json_with_flag<T: Serialize>(value: &T, flag_key: &str, enabled: bool) -> Option<Value> {
    let mut json_value = serde_json::to_value(value).ok()?;
    if enabled && let Value::Object(ref mut map) = json_value {
        map.insert(flag_key.to_string(), Value::Bool(true));
    }
    Some(json_value)
}

pub fn to_tagged_json<T: Serialize>(resource: &str, value: &T) -> Option<Value> {
    let mut json_value = serde_json::to_value(value).ok()?;
    match json_value {
        Value::Object(ref mut map) => {
            map.insert("_recurso".to_string(), Value::String(resource.to_string()));
            Some(json_value)
        }
        other => {
            let mut map = Map::new();
            map.insert("_recurso".to_string(), Value::String(resource.to_string()));
            map.insert("valor".to_string(), other);
            Some(Value::Object(map))
        }
    }
}

pub fn order_snapshot(resource: &str, mut items: Vec<OrderSnapshotItem>) -> Value {
    items.sort_by_key(|item| (item.orden, item.id));
    json!({
        "_recurso": resource,
        "elementos": items,
    })
}

pub fn escape_ilike_pattern(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_methods_case_insensitively() {
        assert_eq!(HistoryMethod::parse("post"), Some(HistoryMethod::Post));
        assert_eq!(HistoryMethod::parse(" PATCH "), Some(HistoryMethod::Patch));
        assert_eq!(HistoryMethod::parse("PuT"), Some(HistoryMethod::Put));
        assert_eq!(HistoryMethod::parse("DELETE"), Some(HistoryMethod::Delete));
        assert_eq!(HistoryMethod::parse("GET"), None);
        assert_eq!(HistoryMethod::parse(""), None);
    }

    #[test]
    fn validates_and_clamps_history_filters() {
        let defaults = ValidatedHistoryFilter::from_query(&HistoryQuery::default()).unwrap();
        assert_eq!(defaults.limit, DEFAULT_HISTORY_LIMIT);
        assert_eq!(defaults.offset, 0);
        assert_eq!(defaults.method, None);
        assert_eq!(defaults.user_id, None);
        assert_eq!(defaults.search_pattern, None);

        let clamped = ValidatedHistoryFilter::from_query(&HistoryQuery {
            method: Some(" patch ".into()),
            user_id: Some(7),
            search: Some("  100%_test\\x ".into()),
            limit: Some(500),
            offset: Some(20),
            service: None,
        })
        .unwrap();
        assert_eq!(clamped.method, Some(HistoryMethod::Patch));
        assert_eq!(clamped.user_id, Some(7));
        assert_eq!(
            clamped.search_pattern.as_deref(),
            Some("%100\\%\\_test\\\\x%")
        );
        assert_eq!(clamped.limit, MAX_HISTORY_LIMIT);
        assert_eq!(clamped.offset, 20);
    }

    #[test]
    fn rejects_invalid_history_filters() {
        assert!(
            ValidatedHistoryFilter::from_query(&HistoryQuery {
                method: Some("GET".into()),
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            ValidatedHistoryFilter::from_query(&HistoryQuery {
                user_id: Some(0),
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            ValidatedHistoryFilter::from_query(&HistoryQuery {
                limit: Some(0),
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            ValidatedHistoryFilter::from_query(&HistoryQuery {
                offset: Some(-1),
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            ValidatedHistoryFilter::from_query(&HistoryQuery {
                search: Some("a".repeat(MAX_HISTORY_SEARCH_LEN + 1)),
                ..Default::default()
            })
            .is_err()
        );
    }

    #[test]
    fn snapshot_helpers_annotate_and_sort_cleanly() {
        #[derive(Serialize)]
        struct Dummy {
            id: i64,
            name: &'static str,
        }

        let flagged = to_json_with_flag(&Dummy { id: 1, name: "A" }, "imagen_actualizada", true)
            .unwrap();
        assert_eq!(flagged["imagen_actualizada"], Value::Bool(true));

        let unflagged =
            to_json_with_flag(&Dummy { id: 1, name: "A" }, "imagen_actualizada", false).unwrap();
        assert!(unflagged.get("imagen_actualizada").is_none());

        let tagged = to_tagged_json("usuario", &Dummy { id: 2, name: "B" }).unwrap();
        assert_eq!(tagged["_recurso"], Value::String("usuario".into()));
        assert_eq!(tagged["name"], Value::String("B".into()));

        let order = order_snapshot(
            "orden_noticias",
            vec![
                OrderSnapshotItem {
                    id: 10,
                    label: "Segunda".into(),
                    orden: 1,
                },
                OrderSnapshotItem {
                    id: 20,
                    label: "Primera".into(),
                    orden: 0,
                },
            ],
        );
        assert_eq!(order["_recurso"], "orden_noticias");
        assert_eq!(order["elementos"][0]["id"], 20);
        assert_eq!(order["elementos"][1]["id"], 10);
    }
}
