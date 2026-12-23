use crate::state::AppState;
use axum::Router;
use std::sync::Arc;

mod auth;
mod bingo;
mod equipo;
mod evento;
mod health;
mod history;
mod img_donation;
mod instagram;
mod logro;
mod logro_fav;
mod maintenance;
mod metodo_donacion;
mod noticia;
mod profile;
mod roles;
mod service;
mod user;
mod voluntariado;
// mod whatsapp;
mod whatsapp_webhook;

pub(crate) fn router() -> Router<Arc<AppState>> {
    Router::new()
        .merge(bingo::routes())
        .merge(voluntariado::routes())
        .merge(equipo::routes())
        .merge(logro::routes())
        .merge(logro_fav::routes())
        .merge(img_donation::routes())
        .merge(instagram::routes())
        .merge(maintenance::routes())
        // .merge(whatsapp::routes())
        .merge(whatsapp_webhook::routes())
        .merge(auth::routes())
        .merge(profile::routes())
        .merge(user::routes())
        .merge(roles::routes())
        .merge(service::routes())
        .merge(metodo_donacion::routes())
        .merge(evento::routes())
        .merge(health::routes())
        .merge(history::routes())
        .merge(noticia::routes())
}
