use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize)]
pub(crate) struct InstagramStatus {
    pub(crate) connected: bool,
    pub(crate) username: Option<String>,
    pub(crate) expires_at: Option<DateTime<Utc>>,
    pub(crate) error: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct InstagramConnectUrl {
    pub(crate) url: String,
}

#[derive(Deserialize)]
pub(crate) struct InstagramCallback {
    pub(crate) code: Option<String>,
    pub(crate) state: Option<Uuid>,
    pub(crate) error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct InstagramMaintenanceOutcome {
    pub(crate) token_checked: bool,
    pub(crate) token_connected: bool,
    pub(crate) token_refreshed: bool,
    pub(crate) token_error: Option<String>,
    pub(crate) temp_batches_scanned: usize,
    pub(crate) temp_batches_cleaned: usize,
}

pub(crate) struct InstagramConnection {
    pub(crate) user_id: String,
    pub(crate) username: String,
    pub(crate) token: String,
    pub(crate) expires_at: DateTime<Utc>,
}

pub(crate) struct PublishOutcome {
    pub(crate) id: String,
    pub(crate) comments_warning: bool,
}
