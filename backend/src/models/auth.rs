use crate::{error::ApiError, models::service::Service};

#[derive(Debug, Clone)]
pub(crate) struct AuthUserData {
    pub(crate) id: i64,
    pub(crate) auth_version: i64,
    pub(crate) username: String,
    pub(crate) permissions: Vec<Service>,
}

impl AuthUserData {
    pub(crate) fn has_permission(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p.name == permission)
    }

    pub(crate) fn service_id(&self, permission: &str) -> Option<i64> {
        self.permissions
            .iter()
            .find(|p| p.name == permission)
            .map(|p| p.id)
    }

    pub(crate) fn require(&self, permission: &str) -> Result<(), ApiError> {
        if self.has_permission(permission) {
            Ok(())
        } else {
            Err(ApiError::Forbidden)
        }
    }

    pub(crate) fn require_service(&self, permission: &str) -> Result<i64, ApiError> {
        self.service_id(permission).ok_or(ApiError::Forbidden)
    }

    #[cfg(test)]
    pub(crate) fn require_any(&self, permissions: &[&str]) -> Result<(), ApiError> {
        if permissions.iter().any(|p| self.has_permission(p)) {
            Ok(())
        } else {
            Err(ApiError::Forbidden)
        }
    }

    #[cfg(test)]
    pub(crate) fn require_all(&self, permissions: &[&str]) -> Result<(), ApiError> {
        if permissions.iter().all(|p| self.has_permission(p)) {
            Ok(())
        } else {
            Err(ApiError::Forbidden)
        }
    }
}
