use crate::models::img_donation::BatchStatus;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool, Row};
use uuid::Uuid;

#[derive(Debug, FromRow)]
pub(crate) struct StoredInstagramConnection {
    pub(crate) external_user_id: String,
    pub(crate) username: String,
    pub(crate) access_token_enc: String,
    pub(crate) expires_at: DateTime<Utc>,
}

/* ==========================================================
   SOCIAL CONNECTIONS & OAUTH STATES
========================================================== */

pub(crate) async fn create_oauth_state(
    db: &PgPool,
    state_id: Uuid,
    initiated_by: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO social_oauth_states (state, platform, initiated_by, expires_at)
         VALUES ($1, 'instagram', $2, now() + interval '10 minutes')",
    )
    .bind(state_id)
    .bind(initiated_by)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn consume_oauth_state(
    db: &PgPool,
    state_id: Uuid,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(
        "DELETE FROM social_oauth_states
         WHERE state = $1
           AND platform = 'instagram'
           AND expires_at > now()
         RETURNING initiated_by",
    )
    .bind(state_id)
    .fetch_optional(db)
    .await
}

pub(crate) async fn get_connection(
    db: &PgPool,
) -> Result<Option<StoredInstagramConnection>, sqlx::Error> {
    sqlx::query_as::<_, StoredInstagramConnection>(
        "SELECT external_user_id, username, access_token_enc, expires_at
         FROM social_connections
         WHERE platform = 'instagram'",
    )
    .fetch_optional(db)
    .await
}

pub(crate) async fn get_connection_expires_at(
    db: &PgPool,
) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
    sqlx::query_scalar("SELECT expires_at FROM social_connections WHERE platform = 'instagram'")
        .fetch_optional(db)
        .await
}

pub(crate) async fn fetch_connection_snapshot(db: &PgPool) -> Option<Value> {
    let row = sqlx::query(
        "SELECT platform, external_user_id, username, expires_at
         FROM social_connections
         WHERE platform = 'instagram'",
    )
    .fetch_optional(db)
    .await
    .ok()??;

    let platform: String = row.get("platform");
    let external_user_id: String = row.get("external_user_id");
    let username: Option<String> = row.get("username");
    let expires_at: Option<DateTime<Utc>> = row.get("expires_at");

    Some(json!({
        "_recurso": "conexion_instagram",
        "platform": platform,
        "external_user_id": external_user_id,
        "username": username,
        "expires_at": expires_at,
    }))
}

pub(crate) async fn upsert_connection(
    db: &PgPool,
    external_user_id: &str,
    username: &str,
    access_token_enc: &str,
    expires_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO social_connections (
            platform,
            external_user_id,
            username,
            access_token_enc,
            expires_at
        )
        VALUES ('instagram', $1, $2, $3, $4)
        ON CONFLICT (platform)
        DO UPDATE SET
            external_user_id = EXCLUDED.external_user_id,
            username = EXCLUDED.username,
            access_token_enc = EXCLUDED.access_token_enc,
            expires_at = EXCLUDED.expires_at,
            updated_at = now()",
    )
    .bind(external_user_id)
    .bind(username)
    .bind(access_token_enc)
    .bind(expires_at)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn update_refreshed_token(
    db: &PgPool,
    new_token_enc: &str,
    new_expires_at: DateTime<Utc>,
    previous_token_enc: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE social_connections
         SET access_token_enc = $1, expires_at = $2, updated_at = NOW()
         WHERE platform = 'instagram' AND access_token_enc = $3",
    )
    .bind(new_token_enc)
    .bind(new_expires_at)
    .bind(previous_token_enc)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn delete_connection(db: &PgPool) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM social_connections WHERE platform = 'instagram'")
        .execute(db)
        .await?;

    Ok(result.rows_affected())
}

/* ==========================================================
   INSTAGRAM PUBLICATIONS (DONATION BATCHES)
========================================================== */

pub(crate) async fn start_publication(db: &PgPool, request_id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO instagram_publications (request_id, status)
         VALUES ($1, 'processing')
         ON CONFLICT DO NOTHING",
    )
    .bind(request_id)
    .execute(db)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub(crate) async fn mark_publication_published(
    db: &PgPool,
    request_id: Uuid,
    website_count: i32,
    media_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE instagram_publications
         SET status = 'published', website_count = $2, media_id = $3, updated_at = now()
         WHERE request_id = $1",
    )
    .bind(request_id)
    .bind(website_count)
    .bind(media_id)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn mark_publication_temp_cleaned(
    db: &PgPool,
    request_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE instagram_publications
         SET temp_cleaned_at = now()
         WHERE request_id = $1",
    )
    .bind(request_id)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn mark_publication_skipped(
    db: &PgPool,
    request_id: Uuid,
    website_count: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE instagram_publications
         SET status = 'published', website_count = $2, temp_cleaned_at = now(), updated_at = now()
         WHERE request_id = $1",
    )
    .bind(request_id)
    .bind(website_count)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn mark_publication_unknown(
    db: &PgPool,
    request_id: Uuid,
    website_count: i32,
    message: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE instagram_publications
         SET status = 'unknown', website_count = $2, message = $3, updated_at = now()
         WHERE request_id = $1",
    )
    .bind(request_id)
    .bind(website_count)
    .bind(message)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn mark_publication_failed(
    db: &PgPool,
    request_id: Uuid,
    website_count: i32,
    message: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE instagram_publications
         SET status = 'failed', website_count = $2, message = $3, updated_at = now()
         WHERE request_id = $1",
    )
    .bind(request_id)
    .bind(website_count)
    .bind(message)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn get_publication_status(
    db: &PgPool,
    request_id: Uuid,
) -> Result<Option<BatchStatus>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT status, website_count, media_id, message
         FROM instagram_publications
         WHERE request_id = $1",
    )
    .bind(request_id)
    .fetch_optional(db)
    .await?;

    Ok(row.map(|row| BatchStatus {
        status: row.get("status"),
        website_count: row.get("website_count"),
        media_id: row.get("media_id"),
        message: row.get("message"),
    }))
}

pub(crate) async fn find_stale_temp_publications(db: &PgPool) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT request_id
         FROM instagram_publications
         WHERE temp_cleaned_at IS NULL
           AND created_at < now() - interval '48 hours'
         LIMIT 100",
    )
    .fetch_all(db)
    .await
}

pub(crate) async fn mark_stale_publication_cleaned(
    db: &PgPool,
    request_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE instagram_publications
         SET temp_cleaned_at = now(),
             status = CASE WHEN status = 'processing' THEN 'unknown' ELSE status END
         WHERE request_id = $1
           AND temp_cleaned_at IS NULL",
    )
    .bind(request_id)
    .execute(db)
    .await?;

    Ok(())
}
