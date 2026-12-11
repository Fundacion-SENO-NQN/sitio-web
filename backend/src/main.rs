mod auth;
mod config;
mod constants;
mod db;
mod error;
mod handlers;
mod infra;
mod models;
mod repositories;
mod routes;
mod services;
mod state;
#[cfg(test)]
mod test;
mod utils;

use crate::{config::AppConfig, state::AppState};
use axum::{
    extract::DefaultBodyLimit,
    http::{
        Method,
        header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE},
    },
};
use dotenvy::dotenv;
use std::{sync::Arc, time::Duration};
use tower_http::cors::CorsLayer;
use tracing::{error, info, warn};

const DEFAULT_GLOBAL_BODY_LIMIT: usize = 256 * 1024;
const SHUTDOWN_BACKGROUND_GRACE: Duration = Duration::from_secs(25);
const INSTAGRAM_MAINTENANCE_INTERVAL: Duration = Duration::from_secs(12 * 60 * 60);

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Loads .env locally. On Fly.io, variables come from Fly secrets and fly.toml.
    dotenv().ok();
    tracing_subscriber::fmt::init();

    let config = AppConfig::from_env()?;
    let cors = build_cors_layer(&config);
    let state = Arc::new(AppState::from_config(&config).await?);

    spawn_instagram_maintenance(state.clone(), config.instagram_maintenance_in_process);

    let app = routes::router()
        .with_state(state.clone())
        .layer(DefaultBodyLimit::max(DEFAULT_GLOBAL_BODY_LIMIT))
        .layer(cors);

    let listener = tokio::net::TcpListener::bind(&config.address).await?;
    info!(address = %config.address, "HTTP server listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    drain_background_tasks(&state).await;
    state.db.close().await;
    Ok(())
}

fn build_cors_layer(config: &AppConfig) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(config.allowed_origins.clone())
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE, ACCEPT])
}

fn spawn_instagram_maintenance(state: Arc<AppState>, in_process: bool) {
    if !in_process {
        info!(
            "Instagram in-process maintenance disabled: expecting external trigger on /internal/maintenance/instagram"
        );
        return;
    }

    // Keep long-lived Instagram tokens alive and clean temporary R2 images while
    // this Fly machine is running. When externalized via Supabase pg_cron +
    // /internal/maintenance/instagram, set INSTAGRAM_MAINTENANCE_IN_PROCESS=false.
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(INSTAGRAM_MAINTENANCE_INTERVAL);
        loop {
            timer.tick().await;
            let _ = state.instagram.run_maintenance(&state.db, &state.r2).await;
        }
    });
}

async fn drain_background_tasks(state: &AppState) {
    let pending = state.background_tasks.active_count();
    if pending == 0 {
        return;
    }

    info!(pending, "Waiting for background tasks before shutdown");
    if !state
        .background_tasks
        .wait_for_idle(SHUTDOWN_BACKGROUND_GRACE)
        .await
    {
        warn!("Shutdown grace period elapsed with background tasks still running");
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            error!(error = %err, "Failed to listen for Ctrl+C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(err) => {
                error!(error = %err, "Failed to install SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    info!("Shutdown signal received, draining connections");
}
