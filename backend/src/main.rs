use crate::{
    error::api_error::{ApiError, ApiResult},
    routes::{
        bingo,
        equipo,
        evento,
        health,
        history,
        img_donation,
        instagram,
        logro,
        logro_fav,
        maintenance,
        metodo_donacion,
        noticia,
        roles,
        service,
        user,
        voluntariado,
        //whatsapp,
    },
    services::{
        background_tasks::BackgroundTaskTracker,
        email::EmailService,
        frontend_rebuild::FrontendRebuildService,
        instagram::InstagramService,
        // whatsapp::WhatsAppService,
    },
};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{
        HeaderValue, Method,
        header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE},
    },
};
use dotenvy::dotenv;
use sqlx::PgPool;
use std::{env, sync::Arc, time::Duration};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tower_http::cors::CorsLayer;

mod auth;
mod db;
mod error;
mod handlers;
mod models;
mod repositories;
mod routes;
mod services;
mod utils;

const DEFAULT_GLOBAL_BODY_LIMIT: usize = 256 * 1024;
const MEDIA_SLOT_WAIT_TIMEOUT: Duration = Duration::from_secs(60);
const SHUTDOWN_BACKGROUND_GRACE: Duration = Duration::from_secs(25);
const MIN_MAINTENANCE_SECRET_LEN: usize = 32;

pub struct AppState {
    pub profile: services::profile::ProfileService,
    pub password_reset: services::password_reset::PasswordResetService,
    pub email: EmailService,
    pub db: PgPool,
    pub r2: utils::r2::R2Storage,
    pub frontend_rebuild: FrontendRebuildService,
    pub instagram: InstagramService,
    // pub whatsapp: WhatsAppService,
    pub jwt_secret: String,
    pub media_slots: Arc<Semaphore>,
    pub background_tasks: BackgroundTaskTracker,
    pub internal_maintenance_secret: Option<String>,
}

impl AppState {
    pub async fn acquire_media_slot(&self) -> ApiResult<OwnedSemaphorePermit> {
        tokio::time::timeout(
            MEDIA_SLOT_WAIT_TIMEOUT,
            self.media_slots.clone().acquire_owned(),
        )
        .await
        .map_err(|_| {
            ApiError::ServiceUnavailable(
                "Hay varias cargas de imágenes en curso. Volvé a intentar en un momento.".into(),
            )
        })?
        .map_err(|_| ApiError::InternalServerError)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Loads .env locally.
    // On Fly.io, the variables will come from Fly secrets and fly.toml.
    dotenv().ok();

    /* ========================================================
     * SERVER ADDRESS
     * ====================================================== */

    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let address = format!("0.0.0.0:{port}");

    /* ========================================================
     * CORS
     * ====================================================== */

    /*
     * Example:
     *
     * CORS_ALLOWED_ORIGINS=http://localhost:4321,https://plataforma.fundacionseno.org
     *
     * Origins must not contain a trailing slash.
     */
    let cors_origins = env::var("CORS_ALLOWED_ORIGINS").expect("CORS_ALLOWED_ORIGINS must be set");

    let allowed_origins: Vec<HeaderValue> = cors_origins
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(|origin| origin.parse::<HeaderValue>())
        .collect::<Result<Vec<_>, _>>()?;

    if allowed_origins.is_empty() {
        return Err("CORS_ALLOWED_ORIGINS cannot be empty".into());
    }
    let cors = CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE, ACCEPT]);

    /* ========================================================
     * DATABASE AND STATE
     * ====================================================== */

    let db = db::connection::connect().await?;

    let email = EmailService::from_env().expect("No se pudo configurar el servicio de correo");

    let r2 = utils::r2::R2Storage::from_env()
        .await
        .expect("No se pudo cargar r2");
    let frontend_rebuild = FrontendRebuildService::from_env(db.clone());
    let instagram = InstagramService::from_env()?;
    // let whatsapp = WhatsAppService::from_env()?;
    frontend_rebuild.clone().start();
    // whatsapp.clone().start(db.clone());
    let jwt_secret = env::var("JWT_SECRET").expect("JWT_SECRET no encontrado");
    let media_concurrency = env::var("MEDIA_MAX_CONCURRENCY")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .map(|value| value.clamp(1, 4))
        .unwrap_or(1);
    let internal_maintenance_secret = read_maintenance_secret()?;

    let state = Arc::new(AppState {
        profile: services::profile::ProfileService::default(),
        password_reset: services::password_reset::PasswordResetService::from_env()?,
        db,
        email,
        r2,
        frontend_rebuild,
        instagram,
        // whatsapp,
        jwt_secret,
        media_slots: Arc::new(Semaphore::new(media_concurrency)),
        background_tasks: BackgroundTaskTracker::default(),
        internal_maintenance_secret,
    });

    if read_bool_env("INSTAGRAM_MAINTENANCE_IN_PROCESS", true) {
        // Keep long-lived Instagram tokens alive and clean temporary R2 images
        // while this Fly machine is running. When externalized via Supabase
        // pg_cron + /internal/maintenance/instagram, set
        // INSTAGRAM_MAINTENANCE_IN_PROCESS=false.
        let refresh_state = state.clone();
        tokio::spawn(async move {
            let mut timer = tokio::time::interval(Duration::from_secs(12 * 60 * 60));
            loop {
                timer.tick().await;
                let _ = refresh_state
                    .instagram
                    .run_maintenance(&refresh_state.db, &refresh_state.r2)
                    .await;
            }
        });
    } else {
        println!(
            "Instagram in-process maintenance disabled: \
             expecting external trigger on /internal/maintenance/instagram."
        );
    }

    /* ========================================================
     * ROUTES
     * ====================================================== */

    let app = Router::new()
        .merge(bingo::routes())
        .merge(voluntariado::routes())
        .merge(equipo::routes())
        .merge(logro::routes())
        .merge(logro_fav::routes())
        .merge(img_donation::routes())
        .merge(instagram::routes())
        .merge(maintenance::routes())
        // .merge(whatsapp::routes())
        .merge(routes::auth::routes())
        .merge(routes::profile::routes())
        .merge(user::routes())
        .merge(roles::routes())
        .merge(service::routes())
        .merge(metodo_donacion::routes())
        .merge(evento::routes())
        .merge(health::routes())
        .merge(history::routes())
        .merge(noticia::routes())
        // Shared state and middleware
        .with_state(state.clone())
        .layer(DefaultBodyLimit::max(DEFAULT_GLOBAL_BODY_LIMIT))
        .layer(cors);

    /* ========================================================
     * START SERVER WITH GRACEFUL SHUTDOWN
     * ====================================================== */

    let listener = tokio::net::TcpListener::bind(&address).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    let pending = state.background_tasks.active_count();
    if pending > 0 {
        println!("Waiting for {pending} background task(s) before shutdown...");
        if !state
            .background_tasks
            .wait_for_idle(SHUTDOWN_BACKGROUND_GRACE)
            .await
        {
            eprintln!("Shutdown grace period elapsed with background task(s) still running");
        }
    }

    state.db.close().await;
    Ok(())
}

fn read_maintenance_secret() -> Result<Option<String>, Box<dyn std::error::Error>> {
    let raw = env::var("INTERNAL_MAINTENANCE_SECRET")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    if let Some(ref secret) = raw
        && secret.len() < MIN_MAINTENANCE_SECRET_LEN
    {
        return Err(format!(
            "INTERNAL_MAINTENANCE_SECRET debe tener al menos {MIN_MAINTENANCE_SECRET_LEN} caracteres"
        )
        .into());
    }

    Ok(raw)
}

fn read_bool_env(name: &str, default: bool) -> bool {
    env::var(name)
        .ok()
        .map(|value| match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" => true,
            "0" | "false" | "no" => false,
            _ => default,
        })
        .unwrap_or(default)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            eprintln!("Failed to listen for Ctrl+C: {error}");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                eprintln!("Failed to install SIGTERM handler: {error}");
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
    println!("Shutdown signal received, draining connections...");
}
