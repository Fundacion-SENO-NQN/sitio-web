use crate::{handlers::role, state::AppState};
use axum::{Router, routing::get};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/roles", get(role::get_all_roles))
        .route(
            "/roles/{id}",
            get(role::get_role_with_service_by_id)
                .patch(role::patch_role)
                .delete(role::delete_role),
        )
        .route(
            "/roles-services",
            get(role::get_all_roles_with_services).post(role::post_role),
        )
        .route(
            "/roles-service/{id}",
            get(role::get_role_with_service_by_id),
        )
}
