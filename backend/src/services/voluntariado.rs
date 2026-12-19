use crate::{
    error::{ApiError, ApiResult},
    models::voluntariado::{CreateSolicitudVoluntariado, SolicitudVoluntariadoResponse},
    repositories::voluntariado as repository,
    state::AppState,
};
use tracing::{error, warn};
use validator::Validate;

pub(crate) async fn create_solicitud(
    state: &AppState,
    payload: CreateSolicitudVoluntariado,
) -> ApiResult<SolicitudVoluntariadoResponse> {
    let solicitud = payload.normalize();

    solicitud.validate().map_err(|validation_error| {
        warn!(error = ?validation_error, "Solicitud de voluntariado inválida");
        ApiError::BadRequest("Revisa los datos ingresados en el formulario".to_owned())
    })?;

    if !solicitud.acepta_contacto {
        return Err(ApiError::BadRequest(
            "Debes autorizar a la Fundación a contactarte".to_owned(),
        ));
    }

    let _email_permit = state.password_reset.email_slot().ok_or_else(|| {
        ApiError::ServiceUnavailable(
            "Hay varias solicitudes en curso. Volvé a intentar en un minuto.".into(),
        )
    })?;

    let created = repository::create(&state.db, &solicitud)
        .await
        .map_err(|database_error| {
            error!(
                error = ?database_error,
                "No se pudo guardar la solicitud de voluntariado"
            );
            ApiError::InternalServerError
        })?;

    if let Err(email_error) = state
        .email
        .send_volunteer_request(created.id, &solicitud)
        .await
    {
        error!(
            solicitud_id = created.id,
            error = %email_error,
            "No se pudo enviar el correo de voluntariado"
        );

        if let Err(database_error) =
            repository::mark_email_error(&state.db, created.id, &email_error).await
        {
            error!(
                solicitud_id = created.id,
                error = ?database_error,
                "No se pudo registrar el error de correo"
            );
        }

        return Err(ApiError::ServiceUnavailable(
            concat!(
                "La solicitud quedó registrada, pero no pudimos enviar ",
                "la notificación por correo. No es necesario volver a ",
                "completar el formulario."
            )
            .to_owned(),
        ));
    }

    if let Err(database_error) = repository::mark_email_sent(&state.db, created.id).await {
        // Email was already delivered; keep request successful and log DB inconsistency.
        error!(
            solicitud_id = created.id,
            error = ?database_error,
            "El correo fue enviado, pero no se pudo actualizar su estado"
        );
    }

    Ok(SolicitudVoluntariadoResponse {
        id: created.id,
        message: concat!(
            "Tu solicitud fue enviada correctamente. ",
            "Fundación SENO se comunicará contigo por correo electrónico."
        )
        .to_owned(),
    })
}
