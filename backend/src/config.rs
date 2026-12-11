use axum::http::HeaderValue;
use std::env;

const DEFAULT_PORT: &str = "8080";
const MIN_MAINTENANCE_SECRET_LEN: usize = 32;

pub(crate) struct AppConfig {
    pub(crate) address: String,
    pub(crate) allowed_origins: Vec<HeaderValue>,
    pub(crate) jwt_secret: String,
    pub(crate) media_concurrency: usize,
    pub(crate) internal_maintenance_secret: Option<String>,
    pub(crate) instagram_maintenance_in_process: bool,
}

impl AppConfig {
    pub(crate) fn from_env() -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let port = env::var("PORT").unwrap_or_else(|_| DEFAULT_PORT.to_owned());
        let address = format!("0.0.0.0:{port}");

        let allowed_origins = read_cors_origins()?;
        let jwt_secret = required_env("JWT_SECRET")?;
        let media_concurrency = read_clamped_usize_env("MEDIA_MAX_CONCURRENCY", 1, 1, 4);
        let internal_maintenance_secret = read_maintenance_secret()?;
        let instagram_maintenance_in_process =
            read_bool_env("INSTAGRAM_MAINTENANCE_IN_PROCESS", true);

        Ok(Self {
            address,
            allowed_origins,
            jwt_secret,
            media_concurrency,
            internal_maintenance_secret,
            instagram_maintenance_in_process,
        })
    }
}

fn read_cors_origins() -> Result<Vec<HeaderValue>, Box<dyn std::error::Error + Send + Sync>> {
    let cors_origins = required_env("CORS_ALLOWED_ORIGINS")?;

    let allowed_origins: Vec<HeaderValue> = cors_origins
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(str::parse::<HeaderValue>)
        .collect::<Result<Vec<_>, _>>()?;

    if allowed_origins.is_empty() {
        return Err("CORS_ALLOWED_ORIGINS cannot be empty".into());
    }

    Ok(allowed_origins)
}

fn read_maintenance_secret() -> Result<Option<String>, Box<dyn std::error::Error + Send + Sync>> {
    let raw = optional_trimmed_env("INTERNAL_MAINTENANCE_SECRET");

    if let Some(ref secret) = raw
        && secret.len() < MIN_MAINTENANCE_SECRET_LEN
    {
        return Err(format!(
            "INTERNAL_MAINTENANCE_SECRET debe tener al menos {MIN_MAINTENANCE_SECRET_LEN} caracteres"
        )
        .into());
    }

    Ok(raw)
}

pub(crate) fn required_env(name: &str) -> Result<String, String> {
    env::var(name).map_err(|_| format!("Falta la variable de entorno {name}"))
}

pub(crate) fn optional_trimmed_env(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(crate) fn read_bool_env(name: &str, default: bool) -> bool {
    env::var(name)
        .ok()
        .map(|value| match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" => true,
            "0" | "false" | "no" => false,
            _ => default,
        })
        .unwrap_or(default)
}

pub(crate) fn read_u32_env(name: &str, default: u32) -> u32 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(default)
}

pub(crate) fn read_u64_env(name: &str, default: u64) -> u64 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default)
}

pub(crate) fn read_positive_i64_env(name: &str, default: i64) -> i64 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

pub(crate) fn read_positive_u64_env(name: &str, default: u64) -> u64 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

pub(crate) fn read_clamped_usize_env(name: &str, default: usize, min: usize, max: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .map(|value| value.clamp(min, max))
        .unwrap_or(default)
}
