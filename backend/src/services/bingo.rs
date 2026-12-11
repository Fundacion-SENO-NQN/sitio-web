use crate::{
    error::{ApiError, ApiResult},
    models::{
        bingo::{Bingo, CreateBingo, UpdateBingo},
        history::{HistoryMethod, to_json},
    },
    repositories,
    state::AppState,
};

pub(crate) async fn list_all(state: &AppState) -> ApiResult<Vec<Bingo>> {
    repositories::bingo::get_all(&state.db).await
}

pub(crate) async fn get_by_id(state: &AppState, id: i64) -> ApiResult<Bingo> {
    repositories::bingo::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)
}

pub(crate) async fn create(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    data: CreateBingo,
) -> ApiResult<Bingo> {
    let bingo = repositories::bingo::create(&state.db, data).await?;

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Post,
        None,
        to_json(&bingo),
    )
    .await;

    Ok(bingo)
}

pub(crate) async fn update(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    id: i64,
    update: UpdateBingo,
) -> ApiResult<Bingo> {
    if update.is_empty() {
        return Err(ApiError::BadRequest("No se enviaron cambios".into()));
    }

    let before_bingo = repositories::bingo::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let bingo = repositories::bingo::update(&state.db, id, update).await?;

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Patch,
        to_json(&before_bingo),
        to_json(&bingo),
    )
    .await;

    Ok(bingo)
}

pub(crate) async fn delete(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    id: i64,
) -> ApiResult<Bingo> {
    let bingo = repositories::bingo::delete(&state.db, id).await?;

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Delete,
        to_json(&bingo),
        None,
    )
    .await;

    Ok(bingo)
}
