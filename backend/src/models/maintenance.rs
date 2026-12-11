use crate::{
    models::instagram::InstagramMaintenanceOutcome, services::frontend_rebuild::RebuildRunOutcome,
};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct MaintenanceRunResponse {
    pub(crate) frontend_rebuild: RebuildRunOutcome,
    pub(crate) instagram: InstagramMaintenanceOutcome,
}
