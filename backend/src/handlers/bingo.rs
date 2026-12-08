use crate::{
    auth::{AuthUser, permissions::ADMIN_BINGOS},
    error::{ApiError, ApiResult},
    infra::multipart::read_short_text,
    models::bingo::{
        Bingo, CreateBingo, UpdateBingo, parse_bool, parse_late_payment_notice, parse_nro_bingo,
        parse_quotes, parse_start_month,
    },
    services,
    state::AppState,
    utils::validation::{normalize_nullable, validate_required_text},
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::sync::Arc;
use tracing::warn;

pub(crate) async fn get_all_bingo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<Bingo>>> {
    user.require(ADMIN_BINGOS)?;
    Ok(Json(services::bingo::list_all(&state).await?))
}

pub(crate) async fn get_bingo_by_id(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Bingo>> {
    user.require(ADMIN_BINGOS)?;
    Ok(Json(services::bingo::get_by_id(&state, id).await?))
}

pub(crate) async fn create_bingo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Bingo>)> {
    let service_id = user.require_service(ADMIN_BINGOS)?;
    let data = parse_create_multipart(multipart).await?;
    let bingo = services::bingo::create(&state, user.id, service_id, data).await?;
    Ok((StatusCode::CREATED, Json(bingo)))
}

pub(crate) async fn patch_bingo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> ApiResult<Json<Bingo>> {
    let service_id = user.require_service(ADMIN_BINGOS)?;
    let update = parse_patch_multipart(multipart).await?;
    let bingo = services::bingo::update(&state, user.id, service_id, id, update).await?;
    Ok(Json(bingo))
}

pub(crate) async fn delete_bingo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Bingo>> {
    let service_id = user.require_service(ADMIN_BINGOS)?;
    let bingo = services::bingo::delete(&state, user.id, service_id, id).await?;
    Ok(Json(bingo))
}

async fn parse_create_multipart(mut multipart: Multipart) -> ApiResult<CreateBingo> {
    let mut data = CreateBingo::default();
    let mut has_start_month = false;
    let mut has_nro_bingo = false;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid bingo multipart body");
        ApiError::BadRequest("Cuerpo multiparte no válido".into())
    })? {
        match field.name() {
            Some("name") => {
                data.name = read_short_text(&mut field, "Nombre inválido").await?;
            }
            Some("last_name") => {
                data.last_name = read_short_text(&mut field, "Apellido inválido").await?;
            }
            Some("phone") => {
                data.phone = read_short_text(&mut field, "Teléfono inválido").await?;
            }
            Some("neighborhood") => {
                data.neighborhood =
                    normalize_nullable(read_short_text(&mut field, "Barrio inválido").await?);
            }
            Some("collection_date") => {
                data.collection_date = normalize_nullable(
                    read_short_text(&mut field, "Fecha de cobro inválida").await?,
                );
            }
            Some("collection_locate") => {
                data.collection_locate = normalize_nullable(
                    read_short_text(&mut field, "Lugar de cobro inválido").await?,
                );
            }
            Some("address") => {
                data.address =
                    normalize_nullable(read_short_text(&mut field, "Dirección inválida").await?);
            }
            Some("locality") => {
                data.locality =
                    normalize_nullable(read_short_text(&mut field, "Localidad inválida").await?);
            }
            Some("start_month") => {
                data.start_month = parse_start_month(
                    &read_short_text(&mut field, "Mes de inicio inválido").await?,
                )?;
                has_start_month = true;
            }
            Some("quote") => {
                data.quote = parse_quotes(&read_short_text(&mut field, "Cuotas inválidas").await?)?;
            }
            Some("nro_bingo") => {
                data.nro_bingo = parse_nro_bingo(
                    &read_short_text(&mut field, "Número de bingo inválido").await?,
                )?;
                has_nro_bingo = true;
            }
            Some("late_payment_notice") => {
                data.late_payment_notice = parse_late_payment_notice(
                    &read_short_text(&mut field, "Aviso automático inválido").await?,
                )?;
            }
            Some("seller") => {
                data.seller =
                    normalize_nullable(read_short_text(&mut field, "Vendedor inválido").await?);
            }
            Some("cancelled") => {
                data.cancelled = parse_bool(
                    &read_short_text(&mut field, "Estado de cancelación inválido").await?,
                    "Estado de cancelación inválido",
                )?;
            }
            _ => {}
        }
    }

    data.name = validate_required_text(data.name, "El nombre es requerido")?;
    data.last_name = validate_required_text(data.last_name, "El apellido es requerido")?;
    data.phone = validate_required_text(data.phone, "El teléfono es requerido")?;

    if !has_start_month {
        return Err(ApiError::BadRequest("El mes de inicio es requerido".into()));
    }
    if !has_nro_bingo {
        return Err(ApiError::BadRequest(
            "El número de bingo es requerido".into(),
        ));
    }

    Ok(data)
}

async fn parse_patch_multipart(mut multipart: Multipart) -> ApiResult<UpdateBingo> {
    let mut update = UpdateBingo::default();

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid bingo multipart body");
        ApiError::BadRequest("Cuerpo multiparte no válido".into())
    })? {
        match field.name() {
            Some("name") => {
                let raw = read_short_text(&mut field, "Nombre inválido").await?;
                update.name = Some(validate_required_text(
                    raw,
                    "El nombre no puede estar vacío",
                )?);
            }
            Some("last_name") => {
                let raw = read_short_text(&mut field, "Apellido inválido").await?;
                update.last_name = Some(validate_required_text(
                    raw,
                    "El apellido no puede estar vacío",
                )?);
            }
            Some("phone") => {
                let raw = read_short_text(&mut field, "Teléfono inválido").await?;
                update.phone = Some(validate_required_text(
                    raw,
                    "El teléfono no puede estar vacío",
                )?);
            }
            Some("neighborhood") => {
                let raw = read_short_text(&mut field, "Barrio inválido").await?;
                update.neighborhood = Some(normalize_nullable(raw));
            }
            Some("collection_date") => {
                let raw = read_short_text(&mut field, "Fecha de cobro inválida").await?;
                update.collection_date = Some(normalize_nullable(raw));
            }
            Some("collection_locate") => {
                let raw = read_short_text(&mut field, "Lugar de cobro inválido").await?;
                update.collection_locate = Some(normalize_nullable(raw));
            }
            Some("address") => {
                let raw = read_short_text(&mut field, "Dirección inválida").await?;
                update.address = Some(normalize_nullable(raw));
            }
            Some("locality") => {
                let raw = read_short_text(&mut field, "Localidad inválida").await?;
                update.locality = Some(normalize_nullable(raw));
            }
            Some("start_month") => {
                let raw = read_short_text(&mut field, "Mes de inicio inválido").await?;
                update.start_month = Some(parse_start_month(&raw)?);
            }
            Some("quote") => {
                let raw = read_short_text(&mut field, "Cuotas inválidas").await?;
                update.quote = Some(parse_quotes(&raw)?);
            }
            Some("nro_bingo") => {
                let raw = read_short_text(&mut field, "Número de bingo inválido").await?;
                update.nro_bingo = Some(parse_nro_bingo(&raw)?);
            }
            Some("late_payment_notice") => {
                let raw = read_short_text(&mut field, "Aviso automático inválido").await?;
                update.late_payment_notice = Some(parse_late_payment_notice(&raw)?);
            }
            Some("seller") => {
                let raw = read_short_text(&mut field, "Vendedor inválido").await?;
                update.seller = Some(normalize_nullable(raw));
            }
            Some("cancelled") => {
                let raw = read_short_text(&mut field, "Estado de cancelación inválido").await?;
                update.cancelled = Some(parse_bool(&raw, "Estado de cancelación inválido")?);
            }
            _ => {}
        }
    }

    Ok(update)
}
