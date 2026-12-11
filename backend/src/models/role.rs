use crate::models::service::Service;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub(crate) struct Role {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(crate) struct RoleRow {
    pub(crate) role_id: i64,
    pub(crate) role_name: String,
    pub(crate) role_created_at: DateTime<Utc>,
    pub(crate) service_id: Option<i64>,
    pub(crate) service_name: Option<String>,
    pub(crate) service_titulo: Option<String>,
    pub(crate) service_url: Option<String>,
    pub(crate) service_created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct RoleWithServices {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) services: Vec<Service>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateRoleRequest {
    pub(crate) name: String,
    pub(crate) service_id: Vec<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PatchRoleRequest {
    pub(crate) name: Option<String>,
    pub(crate) service_id: Option<Vec<i64>>,
}

pub(crate) fn role_snapshot(role: &RoleWithServices) -> Value {
    json!({
        "_recurso": "rol",
        "id": role.id,
        "name": role.name,
        "services": role
            .services
            .iter()
            .map(|service| {
                json!({
                    "id": service.id,
                    "name": service.name,
                    "titulo": service.titulo,
                })
            })
            .collect::<Vec<_>>(),
    })
}
