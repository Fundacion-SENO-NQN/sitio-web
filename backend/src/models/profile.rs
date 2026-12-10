use super::user::UserResponse;
use crate::{
    constants::system::MAX_SETTINGS_BYTES,
    error::{ApiError, ApiResult},
};
use serde::{Deserialize, Serialize};
use validator::ValidateEmail;

// No id, role, active flag, hash or session version can be supplied by the client.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateProfile {
    pub username: String,
    pub email: String,
    pub name: String,
    pub last_name: String,
    pub current_password: String,
}

impl UpdateProfile {
    pub fn normalize_and_validate(mut self) -> ApiResult<Self> {
        self.username = self.username.trim().to_owned();
        self.email = self.email.trim().to_owned();
        self.name = self.name.trim().to_owned();
        self.last_name = self.last_name.trim().to_owned();
        if !(3..=80).contains(&self.username.chars().count())
            || self
                .username
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(ApiError::BadRequest(
                "El usuario debe tener entre 3 y 80 caracteres, sin espacios.".into(),
            ));
        }
        if self.email.len() > 254 || !self.email.validate_email() {
            return Err(ApiError::BadRequest(
                "Ingresá un correo electrónico válido.".into(),
            ));
        }
        for value in [&self.name, &self.last_name] {
            if value.is_empty()
                || value.chars().count() > 100
                || value.chars().any(char::is_control)
            {
                return Err(ApiError::BadRequest(
                    "El nombre y el apellido deben tener entre 1 y 100 caracteres.".into(),
                ));
            }
        }
        validate_current_password(&self.current_password)?;
        Ok(self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdatePassword {
    pub current_password: String,
    pub password: String,
    pub password_confirmation: String,
}

pub fn validate_current_password(value: &str) -> ApiResult<()> {
    // Old accounts may have shorter passwords. Do not trim passwords.
    if value.is_empty() || value.chars().count() > 256 {
        return Err(ApiError::BadRequest("Ingresá tu contraseña actual.".into()));
    }
    Ok(())
}

#[derive(Serialize)]
pub struct ProfileUpdated {
    pub user: UserResponse,
    pub reauthenticate: bool,
}

pub fn validate_profile_settings(value: serde_json::Value) -> ApiResult<serde_json::Value> {
    let Some(map) = value.as_object() else {
        return Err(ApiError::BadRequest(
            "La configuración del perfil debe ser un objeto JSON.".into(),
        ));
    };

    for (key, section) in map {
        if key.is_empty()
            || key.chars().count() > 64
            || key.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(ApiError::BadRequest(
                "Una de las claves de configuración no es válida.".into(),
            ));
        }

        if !section.is_object() {
            return Err(ApiError::BadRequest(
                "Cada sección de configuración debe ser un objeto JSON.".into(),
            ));
        }
    }

    let serialized = serde_json::to_string(&value).map_err(|_| {
        ApiError::BadRequest("No se pudo procesar la configuración del perfil.".into())
    })?;

    if serialized.len() > MAX_SETTINGS_BYTES {
        return Err(ApiError::BadRequest(
            "La configuración del perfil excede el tamaño máximo permitido.".into(),
        ));
    }

    Ok(value)
}
