use crate::{
    config::{optional_trimmed_env, read_bool_env, read_positive_i64_env, read_positive_u64_env},
    repositories::frontend_rebuild as repository,
};
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::Serialize;
use sqlx::PgPool;
use std::{error::Error, io, time::Duration};
use tokio::time::{self, MissedTickBehavior};
use tracing::{error, info};

type DynError = Box<dyn Error + Send + Sync>;

const DEFAULT_REBUILD_DELAY_SECONDS: i64 = 300;
const DEFAULT_POLL_SECONDS: u64 = 15;
const FAILED_RETRY_DELAY_SECONDS: i64 = 60;
const STALE_PROCESSING_MINUTES: i64 = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum RebuildRunOutcome {
    Disabled,
    Idle,
    Triggered { requested_at: DateTime<Utc> },
}

#[derive(Clone)]
pub(crate) struct FrontendRebuildService {
    db: PgPool,
    http: Client,
    deploy_hook_url: Option<String>,
    rebuild_delay_seconds: i64,
    poll_seconds: u64,
    in_process_worker: bool,
}

impl FrontendRebuildService {
    pub(crate) fn from_env(db: PgPool, http: Client) -> Self {
        let deploy_hook_url = optional_trimmed_env("CLOUDFLARE_PAGES_DEPLOY_HOOK");
        let rebuild_delay_seconds = read_positive_i64_env(
            "FRONTEND_REBUILD_DELAY_SECONDS",
            DEFAULT_REBUILD_DELAY_SECONDS,
        );
        let poll_seconds =
            read_positive_u64_env("FRONTEND_REBUILD_POLL_SECONDS", DEFAULT_POLL_SECONDS);
        let in_process_worker = read_bool_env("FRONTEND_REBUILD_IN_PROCESS", true);

        Self {
            db,
            http,
            deploy_hook_url,
            rebuild_delay_seconds,
            poll_seconds,
            in_process_worker,
        }
    }

    pub(crate) fn start(self) {
        println!("Frontend rebuild starting");
        if self.deploy_hook_url.is_none() {
            info!(
                "Frontend rebuild worker disabled: CLOUDFLARE_PAGES_DEPLOY_HOOK is not configured"
            );
            return;
        }

        if !self.in_process_worker {
            info!(
                "Frontend rebuild in-process polling disabled: expecting external trigger on /internal/maintenance/frontend-rebuild"
            );
            return;
        }

        tokio::spawn(async move {
            self.run().await;
        });
        println!("Frontend rebuild started");
    }

    async fn run(self) {
        println!("Frontend rebuild running");
        let mut interval = time::interval(Duration::from_secs(self.poll_seconds));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

        loop {
            interval.tick().await;

            if let Err(err) = self.run_once().await {
                error!(error = %err, "Frontend rebuild worker error");
            }
        }
    }

    /// Manually schedules a rebuild for changes that only touch R2 (not PostgreSQL).
    pub(crate) async fn mark_pending(&self) -> Result<(), sqlx::Error> {
        println!("Frontend rebuild pending");
        if self.deploy_hook_url.is_none() {
            return Ok(());
        }

        repository::mark_pending(&self.db).await
    }

    pub(crate) async fn run_once(&self) -> Result<RebuildRunOutcome, DynError> {
        println!("Frontend rebuild run once");
        let Some(hook_url) = self.deploy_hook_url.as_deref() else {
            return Ok(RebuildRunOutcome::Disabled);
        };

        let Some(claimed) = repository::claim_pending(
            &self.db,
            self.rebuild_delay_seconds,
            STALE_PROCESSING_MINUTES,
        )
        .await?
        else {
            return Ok(RebuildRunOutcome::Idle);
        };

        info!(requested_at = %claimed.requested_at, "Triggering frontend rebuild");

        let response_result = self
            .http
            .post(hook_url)
            .timeout(Duration::from_secs(30))
            .send()
            .await;

        match response_result {
            Ok(response) if response.status().is_success() => {
                repository::mark_success(&self.db, claimed.requested_at).await?;
                info!("Cloudflare frontend build was triggered successfully");
                Ok(RebuildRunOutcome::Triggered {
                    requested_at: claimed.requested_at,
                })
            }
            Ok(response) => {
                let status = response.status();
                let response_body = response.text().await.unwrap_or_default();
                let message = format!(
                    "Cloudflare deploy hook returned {status}: {}",
                    truncate_text(&response_body, 500),
                );
                let db_error = truncate_text(&message, 2000);
                repository::mark_failure(&self.db, FAILED_RETRY_DELAY_SECONDS, &db_error).await?;
                Err(Box::new(io::Error::other(message)))
            }
            Err(err) => {
                let message = err.to_string();
                let db_error = truncate_text(&message, 2000);
                repository::mark_failure(&self.db, FAILED_RETRY_DELAY_SECONDS, &db_error).await?;
                Err(Box::new(err))
            }
        }
    }
}

fn truncate_text(value: &str, maximum_characters: usize) -> String {
    value.chars().take(maximum_characters).collect()
}
