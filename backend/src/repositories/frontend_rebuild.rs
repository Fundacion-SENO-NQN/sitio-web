use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};

#[derive(Debug, FromRow)]
pub(crate) struct ClaimedRebuild {
    pub(crate) requested_at: DateTime<Utc>,
}

pub(crate) async fn mark_pending(db: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO public.frontend_rebuild_state (
            id,
            requested_at,
            processing,
            next_attempt_at,
            last_error
        )
        VALUES (
            1,
            clock_timestamp(),
            false,
            NULL,
            NULL
        )
        ON CONFLICT (id)
        DO UPDATE SET
            requested_at = clock_timestamp(),
            next_attempt_at = NULL,
            last_error = NULL
        "#,
    )
    .execute(db)
    .await?;

    Ok(())
}

/// Atomically claims pending rebuild work so concurrent instances cannot trigger
/// duplicate Cloudflare deploys.
pub(crate) async fn claim_pending(
    db: &PgPool,
    rebuild_delay_seconds: i64,
    stale_processing_minutes: i64,
) -> Result<Option<ClaimedRebuild>, sqlx::Error> {
    sqlx::query_as::<_, ClaimedRebuild>(
        r#"
        UPDATE public.frontend_rebuild_state
        SET
            processing = true,
            processing_started_at = clock_timestamp()
        WHERE
            id = 1
            AND requested_at IS NOT NULL
            AND requested_at <= clock_timestamp() - ($1::bigint * INTERVAL '1 second')
            AND (
                triggered_at IS NULL
                OR requested_at > triggered_at
            )
            AND (
                next_attempt_at IS NULL
                OR next_attempt_at <= clock_timestamp()
            )
            AND (
                processing = false
                OR processing_started_at IS NULL
                OR processing_started_at <= clock_timestamp() - ($2::bigint * INTERVAL '1 minute')
            )
        RETURNING requested_at
        "#,
    )
    .bind(rebuild_delay_seconds)
    .bind(stale_processing_minutes)
    .fetch_optional(db)
    .await
}

pub(crate) async fn mark_success(
    db: &PgPool,
    requested_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    // triggered_at receives the claimed timestamp rather than the latest
    // requested_at so newer changes schedule another build.
    sqlx::query(
        r#"
        UPDATE public.frontend_rebuild_state
        SET
            triggered_at = $1,
            processing = false,
            processing_started_at = NULL,
            next_attempt_at = NULL,
            last_error = NULL
        WHERE id = 1
        "#,
    )
    .bind(requested_at)
    .execute(db)
    .await?;

    Ok(())
}

pub(crate) async fn mark_failure(
    db: &PgPool,
    retry_delay_seconds: i64,
    error_message: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE public.frontend_rebuild_state
        SET
            processing = false,
            processing_started_at = NULL,
            next_attempt_at = clock_timestamp() + ($1::bigint * INTERVAL '1 second'),
            last_error = $2
        WHERE id = 1
        "#,
    )
    .bind(retry_delay_seconds)
    .bind(error_message)
    .execute(db)
    .await?;

    Ok(())
}
