use crate::{
    error::ApiResult,
    models::history::{
        HistoryEntry, HistoryMethod, HistoryPageResponse, ValidatedHistoryFilter, snapshots_differ,
    },
};
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use tracing::{debug, error};

#[derive(Debug, FromRow)]
struct HistoryRow {
    id: i64,
    user_id: i64,
    username: String,
    user_name: String,
    user_last_name: String,
    service_id: i64,
    service_name: String,
    service_titulo: String,
    method: String,
    before_raw: Option<String>,
    after_raw: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<HistoryRow> for HistoryEntry {
    fn from(row: HistoryRow) -> Self {
        Self {
            id: row.id,
            user_id: row.user_id,
            username: row.username,
            user_name: row.user_name,
            user_last_name: row.user_last_name,
            service_id: row.service_id,
            service_name: row.service_name,
            service_titulo: row.service_titulo,
            method: row.method,
            before: parse_optional_json(row.before_raw),
            after: parse_optional_json(row.after_raw),
            created_at: row.created_at,
        }
    }
}

fn parse_optional_json(raw: Option<String>) -> Option<Value> {
    raw.and_then(|text| serde_json::from_str::<Value>(&text).ok())
}

fn serialize_optional_json(value: Option<Value>) -> Result<Option<String>, serde_json::Error> {
    value.map(|val| serde_json::to_string(&val)).transpose()
}

/* ==========================================================
   INSERT / RECORD
========================================================== */

pub async fn insert(
    db: &PgPool,
    user_id: i64,
    service_id: i64,
    method: HistoryMethod,
    before: Option<Value>,
    after: Option<Value>,
) -> Result<i64, sqlx::Error> {
    let before_json = serialize_optional_json(before)
        .map_err(|error| sqlx::Error::Protocol(format!("Invalid history before JSON: {error}")))?;
    let after_json = serialize_optional_json(after)
        .map_err(|error| sqlx::Error::Protocol(format!("Invalid history after JSON: {error}")))?;

    sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO public.history (
            user_id,
            service_id,
            method,
            before,
            after
        )
        VALUES ($1, $2, $3, $4::json, $5::json)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(service_id)
    .bind(method.as_str())
    .bind(before_json)
    .bind(after_json)
    .fetch_one(db)
    .await
}

/// Records an audit entry without failing an already-committed business mutation.
pub async fn record(
    db: &PgPool,
    user_id: i64,
    service_id: i64,
    method: HistoryMethod,
    before: Option<Value>,
    after: Option<Value>,
) {
    if let Err(err) = insert(db, user_id, service_id, method, before, after).await {
        error!(
            user_id,
            service_id,
            method = %method,
            error = %err,
            "Could not record history entry"
        );
    }
}

/// Records a `PATCH` audit entry only when the update actually changed
/// something. Requests that resend the same values (or only touch volatile
/// timestamps) are silently skipped so the history is not polluted.
pub async fn record_update(
    db: &PgPool,
    user_id: i64,
    service_id: i64,
    before: Option<Value>,
    after: Option<Value>,
) {
    if !snapshots_differ(&before, &after) {
        debug!(
            user_id,
            service_id, "Skipping history entry: update did not change any field"
        );
        return;
    }

    record(db, user_id, service_id, HistoryMethod::Patch, before, after).await;
}

/// Resolves `service_id` from `public.services` by its unique `name` and records an audit entry.
/// Useful in flows without an `AuthUser` extractor (such as OAuth callbacks).
pub async fn record_by_service_name(
    db: &PgPool,
    user_id: i64,
    service_name: &str,
    method: HistoryMethod,
    before: Option<Value>,
    after: Option<Value>,
) {
    let service_id =
        match sqlx::query_scalar::<_, i64>("SELECT id FROM public.services WHERE name = $1")
            .bind(service_name)
            .fetch_optional(db)
            .await
        {
            Ok(Some(id)) => id,
            Ok(None) => {
                error!(
                    service_name,
                    "Could not record history entry: service was not found in public.services"
                );
                return;
            }
            Err(err) => {
                error!(
                    service_name,
                    error = %err,
                    "Could not resolve service_id while recording history"
                );
                return;
            }
        };

    record(db, user_id, service_id, method, before, after).await;
}

/* ==========================================================
   READ / QUERY
========================================================== */

pub async fn list_for_services(
    db: &PgPool,
    service_ids: &[i64],
    filter: &ValidatedHistoryFilter,
) -> ApiResult<HistoryPageResponse> {
    if service_ids.is_empty() {
        return Ok(HistoryPageResponse {
            items: Vec::new(),
            total: 0,
            limit: filter.limit,
            offset: filter.offset,
            has_more: false,
        });
    }

    let method_filter = filter.method.map(|method| method.as_str().to_string());

    let total = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COUNT(*)
        FROM public.history h
        LEFT JOIN public.users u
            ON u.id = h.user_id
        JOIN public.services s
            ON s.id = h.service_id
        WHERE
            h.service_id = ANY($1)
            AND ($2::text IS NULL OR h.method = $2)
            AND ($3::bigint IS NULL OR h.user_id = $3)
            AND (
                $4::text IS NULL
                OR COALESCE(u.username, '') ILIKE $4 ESCAPE '\'
                OR COALESCE(u.name || ' ' || u.last_name, '') ILIKE $4 ESCAPE '\'
                OR h.method ILIKE $4 ESCAPE '\'
                OR COALESCE(h.before::text, '') ILIKE $4 ESCAPE '\'
                OR COALESCE(h.after::text, '') ILIKE $4 ESCAPE '\'
            )
        "#,
    )
    .bind(service_ids)
    .bind(method_filter.as_deref())
    .bind(filter.user_id)
    .bind(filter.search_pattern.as_deref())
    .fetch_one(db)
    .await?;

    let rows = sqlx::query_as::<_, HistoryRow>(
        r#"
        SELECT
            h.id,
            h.user_id,
            COALESCE(u.username, '') AS username,
            COALESCE(u.name, '') AS user_name,
            COALESCE(u.last_name, '') AS user_last_name,
            h.service_id,
            s.name AS service_name,
            COALESCE(s.titulo, s.name) AS service_titulo,
            h.method,
            h.before::text AS before_raw,
            h.after::text AS after_raw,
            h.created_at
        FROM public.history h
        LEFT JOIN public.users u
            ON u.id = h.user_id
        JOIN public.services s
            ON s.id = h.service_id
        WHERE
            h.service_id = ANY($1)
            AND ($2::text IS NULL OR h.method = $2)
            AND ($3::bigint IS NULL OR h.user_id = $3)
            AND (
                $4::text IS NULL
                OR COALESCE(u.username, '') ILIKE $4 ESCAPE '\'
                OR COALESCE(u.name || ' ' || u.last_name, '') ILIKE $4 ESCAPE '\'
                OR h.method ILIKE $4 ESCAPE '\'
                OR COALESCE(h.before::text, '') ILIKE $4 ESCAPE '\'
                OR COALESCE(h.after::text, '') ILIKE $4 ESCAPE '\'
            )
        ORDER BY h.created_at DESC, h.id DESC
        LIMIT $5
        OFFSET $6
        "#,
    )
    .bind(service_ids)
    .bind(method_filter.as_deref())
    .bind(filter.user_id)
    .bind(filter.search_pattern.as_deref())
    .bind(filter.limit)
    .bind(filter.offset)
    .fetch_all(db)
    .await?;

    let items: Vec<HistoryEntry> = rows.into_iter().map(HistoryEntry::from).collect();
    let has_more = filter.offset.saturating_add(items.len() as i64) < total;

    Ok(HistoryPageResponse {
        items,
        total,
        limit: filter.limit,
        offset: filter.offset,
        has_more,
    })
}

pub async fn get_by_id(db: &PgPool, id: i64) -> ApiResult<Option<HistoryEntry>> {
    let row = sqlx::query_as::<_, HistoryRow>(
        r#"
        SELECT
            h.id,
            h.user_id,
            COALESCE(u.username, '') AS username,
            COALESCE(u.name, '') AS user_name,
            COALESCE(u.last_name, '') AS user_last_name,
            h.service_id,
            s.name AS service_name,
            COALESCE(s.titulo, s.name) AS service_titulo,
            h.method,
            h.before::text AS before_raw,
            h.after::text AS after_raw,
            h.created_at
        FROM public.history h
        LEFT JOIN public.users u
            ON u.id = h.user_id
        JOIN public.services s
            ON s.id = h.service_id
        WHERE h.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(db)
    .await?;

    Ok(row.map(HistoryEntry::from))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_and_serializes_optional_json() {
        assert_eq!(parse_optional_json(None), None);
        assert_eq!(
            parse_optional_json(Some(r#"{"id":1,"name":"Test"}"#.into())),
            Some(json!({"id": 1, "name": "Test"}))
        );
        assert_eq!(parse_optional_json(Some("not-json".into())), None);

        assert_eq!(serialize_optional_json(None).unwrap(), None);
        let serialized = serialize_optional_json(Some(json!({"ok": true})))
            .unwrap()
            .unwrap();
        assert_eq!(serialized, r#"{"ok":true}"#);
    }
}
