use crate::{
    auth::{AuthUser, permissions::ADMIN_BINGOS},
    error::ApiResult,
    handlers::multipart::{MediaRule, MultipartForm},
    models::bingo::{
        Bingo, CreateBingo, UpdateBingo, parse_bool, parse_late_payment_notice, parse_nro_bingo,
        parse_quotes, parse_start_month,
    },
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::sync::Arc;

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

async fn parse_create_multipart(multipart: Multipart) -> ApiResult<CreateBingo> {
    let form = MultipartForm::parse(multipart, &[], MediaRule::None).await?;

    Ok(CreateBingo {
        name: form.required_text("name", "El nombre es requerido")?,
        last_name: form.required_text("last_name", "El apellido es requerido")?,
        phone: form.required_text("phone", "El teléfono es requerido")?,
        neighborhood: form.optional_text("neighborhood"),
        collection_date: form.optional_text("collection_date"),
        collection_locate: form.optional_text("collection_locate"),
        address: form.optional_text("address"),
        locality: form.optional_text("locality"),
        seller: form.optional_text("seller"),
        start_month: form.required_parsed(
            "start_month",
            "El mes de inicio es requerido",
            parse_start_month,
        )?,
        nro_bingo: form.required_parsed(
            "nro_bingo",
            "El número de bingo es requerido",
            parse_nro_bingo,
        )?,
        quote: form.optional_parsed("quote", Default::default(), parse_quotes)?,
        late_payment_notice: form.optional_parsed(
            "late_payment_notice",
            Default::default(),
            parse_late_payment_notice,
        )?,
        cancelled: form.optional_parsed("cancelled", false, |v| {
            parse_bool(v, "Estado de cancelación inválido")
        })?,
    })
}

async fn parse_patch_multipart(multipart: Multipart) -> ApiResult<UpdateBingo> {
    let form = MultipartForm::parse(multipart, &[], MediaRule::None).await?;

    Ok(UpdateBingo {
        name: form.patch_non_empty("name", "El nombre no puede estar vacío")?,
        last_name: form.patch_non_empty("last_name", "El apellido no puede estar vacío")?,
        phone: form.patch_non_empty("phone", "El teléfono no puede estar vacío")?,
        neighborhood: form.patch_nullable("neighborhood"),
        collection_date: form.patch_nullable("collection_date"),
        collection_locate: form.patch_nullable("collection_locate"),
        address: form.patch_nullable("address"),
        locality: form.patch_nullable("locality"),
        seller: form.patch_nullable("seller"),
        start_month: form.patch_parsed("start_month", parse_start_month)?,
        quote: form.patch_parsed("quote", parse_quotes)?,
        nro_bingo: form.patch_parsed("nro_bingo", parse_nro_bingo)?,
        late_payment_notice: form.patch_parsed("late_payment_notice", parse_late_payment_notice)?,
        cancelled: form.patch_parsed("cancelled", |v| {
            parse_bool(v, "Estado de cancelación inválido")
        })?,
    })
}
