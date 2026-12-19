pub(crate) mod media {
    pub(crate) const MAX_ICON_SIZE: usize = 512 * 1024;
    pub(crate) const MAX_IMAGE_BYTES: usize = 12 * 1024 * 1024;
    pub(crate) const VALID_IMAGE_TYPES: [&str; 4] =
        ["image/jpeg", "image/png", "image/webp", "image/avif"];
    pub(crate) const MAX_IMAGES: usize = 10;
    pub(crate) const MAX_LOGRO_IMAGES: usize = 3;

    pub(crate) const MAX_GET_OBJECT_BYTES: usize = 15 * 1024 * 1024;
}

pub(crate) mod history {
    pub(crate) const DEFAULT_HISTORY_LIMIT: i64 = 30;
    pub(crate) const MAX_HISTORY_LIMIT: i64 = 100;
    pub(crate) const MAX_HISTORY_SEARCH_LEN: usize = 200;
}

pub(crate) mod donation_methods {
    pub(crate) const MAX_METHOD_NAME_LENGTH: usize = 150;
    pub(crate) const MAX_METHOD_DESCRIPTION_LENGTH: usize = 2_000;
    pub(crate) const MAX_INFORMATION_TITLE_LENGTH: usize = 100;
    pub(crate) const MAX_INFORMATION_VALUE_LENGTH: usize = 500;
}

pub(crate) mod system {
    pub(crate) const MAX_SETTINGS_BYTES: usize = 4096;
    /// Longitud máxima de un identificador en PostgreSQL (NAMEDATALEN - 1).
    pub(crate) const MAX_IDENTIFIER_LENGTH: usize = 63;
}

pub(crate) mod db {
    pub(crate) const DEFAULT_MAX_CONNECTIONS: u32 = 5;
    pub(crate) const DEFAULT_ACQUIRE_TIMEOUT_SECONDS: u64 = 10;
    pub(crate) const DEFAULT_IDLE_TIMEOUT_SECONDS: u64 = 120;
    pub(crate) const DEFAULT_MAX_LIFETIME_SECONDS: u64 = 1800;
    pub(crate) const DEFAULT_SESSION_STATEMENT_CACHE: usize = 32;
    pub(crate) const SUPABASE_TRANSACTION_POOLER_PORT: u16 = 6543;
}

pub(crate) mod avif {
    pub(crate) const MAX_IMAGE_DIMENSION: u32 = 1280;
    pub(crate) const INSTAGRAM_DIMENSION: u32 = 1080;
    pub(crate) const AVIF_SPEED: u8 = 10;
    pub(crate) const AVIF_QUALITY: u8 = 70;
    pub(crate) const AVIF_ENCODE_THREADS: usize = 1;
    pub(crate) const MAX_AVIF_PASSTHROUGH_BYTES: usize = 2 * 1024 * 1024;

    /// Maximum input dimensions and pixel count accepted before decoding pixels.
    /// 16 MP / 64 MiB accommodates high-res photos while keeping peak RAM safely
    /// inside a 256 MB VM during decoding and u8 SIMD resizing.
    pub(crate) const MAX_INPUT_WIDTH: u32 = 8192;
    pub(crate) const MAX_INPUT_HEIGHT: u32 = 8192;
    pub(crate) const MAX_INPUT_PIXELS: u64 = 16_000_000;
    pub(crate) const MAX_DECODE_ALLOC_BYTES: u64 = 64 * 1024 * 1024;
}

pub(crate) mod multipart {
    pub(crate) const MAX_SHORT_TEXT_FIELD_BYTES: usize = 64 * 1024;
    pub(crate) const MAX_LONG_TEXT_FIELD_BYTES: usize = 256 * 1024;
    pub(crate) const MAX_TEXT_FIELDS: usize = 32;
    pub(crate) const MAX_TOTAL_TEXT_BYTES: usize = 512 * 1024;
}

pub(crate) mod body {
    pub(crate) const MAX_BODY_MB: usize = 1024 * 1024;
    pub(crate) const MAX_BODY_SMALL: usize = 13 * MAX_BODY_MB;
    pub(crate) const MAX_BODY_MEDIUM: usize = 37 * MAX_BODY_MB;
    pub(crate) const MAX_BODY_LARGE: usize = 122 * MAX_BODY_MB;
    pub(crate) const MAX_BODY_XLARGE: usize = 125 * MAX_BODY_MB;
}

pub(crate) mod noticia {
    pub(crate) const LATEST_NEWS_LIMIT: i64 = 4;
}
