use crate::config::{read_bool_env, read_u32_env, read_u64_env, required_env};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::{env, str::FromStr, time::Duration};

const DEFAULT_MAX_CONNECTIONS: u32 = 5;
const DEFAULT_ACQUIRE_TIMEOUT_SECONDS: u64 = 10;
const DEFAULT_IDLE_TIMEOUT_SECONDS: u64 = 120;
const DEFAULT_MAX_LIFETIME_SECONDS: u64 = 1800;
const DEFAULT_SESSION_STATEMENT_CACHE: usize = 32;
const SUPABASE_TRANSACTION_POOLER_PORT: u16 = 6543;

pub(crate) async fn connect() -> Result<PgPool, Box<dyn std::error::Error + Send + Sync>> {
    let database_url = required_env("DATABASE_URL")?;
    let connect_options = build_connect_options(&database_url)?;
    let pool_options = build_pool_options();

    let eager_connect = read_bool_env("DB_EAGER_CONNECT", false);
    if eager_connect {
        Ok(pool_options.connect_with(connect_options).await?)
    } else {
        Ok(pool_options.connect_lazy_with(connect_options))
    }
}

pub(crate) fn build_connect_options(database_url: &str) -> Result<PgConnectOptions, sqlx::Error> {
    let options = PgConnectOptions::from_str(database_url)?;
    let default_cache = if options.get_port() == SUPABASE_TRANSACTION_POOLER_PORT {
        0
    } else {
        DEFAULT_SESSION_STATEMENT_CACHE
    };
    let statement_cache_capacity = env::var("DB_STATEMENT_CACHE_CAPACITY")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(default_cache);

    Ok(options.statement_cache_capacity(statement_cache_capacity))
}

fn build_pool_options() -> PgPoolOptions {
    let max_connections = read_u32_env("DB_MAX_CONNECTIONS", DEFAULT_MAX_CONNECTIONS).clamp(1, 20);
    let acquire_timeout = Duration::from_secs(
        read_u64_env(
            "DB_ACQUIRE_TIMEOUT_SECONDS",
            DEFAULT_ACQUIRE_TIMEOUT_SECONDS,
        )
        .clamp(1, 60),
    );
    let idle_timeout = Duration::from_secs(
        read_u64_env("DB_IDLE_TIMEOUT_SECONDS", DEFAULT_IDLE_TIMEOUT_SECONDS).clamp(15, 600),
    );
    let max_lifetime = Duration::from_secs(
        read_u64_env("DB_MAX_LIFETIME_SECONDS", DEFAULT_MAX_LIFETIME_SECONDS).clamp(60, 7200),
    );

    PgPoolOptions::new()
        .max_connections(max_connections)
        .min_connections(0)
        .acquire_timeout(acquire_timeout)
        .idle_timeout(idle_timeout)
        .max_lifetime(max_lifetime)
        .test_before_acquire(true)
}
