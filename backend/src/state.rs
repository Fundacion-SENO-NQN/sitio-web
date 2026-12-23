use crate::{
    config::AppConfig,
    db,
    error::{ApiError, ApiResult},
    infra::r2::R2Storage,
    services::{
        background_tasks::BackgroundTaskTracker,
        email::EmailService,
        frontend_rebuild::FrontendRebuildService,
        instagram::InstagramService,
        password_reset::PasswordResetService,
        profile::ProfileService,
        // whatsapp::WhatsAppService,
        whatsapp_webhook::WhatsAppWebhookService,
    },
};
use sqlx::PgPool;
use std::{sync::Arc, time::Duration};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const MEDIA_SLOT_WAIT_TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) struct AppState {
    pub(crate) profile: ProfileService,
    pub(crate) password_reset: PasswordResetService,
    pub(crate) email: EmailService,
    pub(crate) db: PgPool,
    pub(crate) r2: R2Storage,
    pub(crate) frontend_rebuild: FrontendRebuildService,
    pub(crate) instagram: InstagramService,
    // pub(crate) whatsapp: WhatsAppService,
    pub(crate) whatsapp_webhook: WhatsAppWebhookService,
    pub(crate) jwt_secret: String,
    pub(crate) media_slots: Arc<Semaphore>,
    pub(crate) background_tasks: BackgroundTaskTracker,
    pub(crate) internal_maintenance_secret: Option<String>,
}

impl AppState {
    pub(crate) async fn from_config(
        config: &AppConfig,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let db = db::connection::connect().await?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;
        let email = EmailService::from_env()?;
        let r2 = R2Storage::from_env().await?;
        let frontend_rebuild = FrontendRebuildService::from_env(db.clone(), http.clone());
        let instagram = InstagramService::from_env(http)?;
        // let whatsapp = WhatsAppService::from_env()?;
        let whatsapp_webhook = WhatsAppWebhookService::from_env();
        let password_reset = PasswordResetService::from_env()?;

        frontend_rebuild.clone().start();
        // whatsapp.clone().start(db.clone());

        Ok(Self {
            profile: ProfileService::default(),
            password_reset,
            email,
            db,
            r2,
            frontend_rebuild,
            instagram,
            // whatsapp,
            whatsapp_webhook,
            jwt_secret: config.jwt_secret.clone(),
            media_slots: Arc::new(Semaphore::new(config.media_concurrency)),
            background_tasks: BackgroundTaskTracker::default(),
            internal_maintenance_secret: config.internal_maintenance_secret.clone(),
        })
    }

    pub(crate) async fn acquire_media_slot(&self) -> ApiResult<OwnedSemaphorePermit> {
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
