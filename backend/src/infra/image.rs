use crate::error::{ApiError, ApiResult};
use image::{
    DynamicImage, ExtendedColorType, ImageEncoder, ImageError, ImageFormat, ImageReader, Limits,
    Rgb, RgbImage,
    codecs::{avif::AvifEncoder, jpeg::JpegEncoder},
    error::{LimitError, LimitErrorKind, UnsupportedError, UnsupportedErrorKind},
    imageops::{self, FilterType},
};
use std::io::Cursor;
use tracing::error;

const MAX_IMAGE_DIMENSION: u32 = 1280;
const INSTAGRAM_DIMENSION: u32 = 1080;
const AVIF_SPEED: u8 = 10;
const AVIF_QUALITY: u8 = 70;
const AVIF_ENCODE_THREADS: usize = 1;

/// Maximum input dimensions and pixel count accepted before decoding pixels.
/// 25 MP accommodates standard 12-24 MP smartphone/DSLR photos (e.g. 6000x4000)
/// while blocking decompression bombs before pixel allocation.
pub(crate) const MAX_INPUT_WIDTH: u32 = 8192;
pub(crate) const MAX_INPUT_HEIGHT: u32 = 8192;
pub(crate) const MAX_INPUT_PIXELS: u64 = 25_000_000;
pub(crate) const MAX_DECODE_ALLOC_BYTES: u64 = 100 * 1024 * 1024;

fn decoder_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_INPUT_WIDTH);
    limits.max_image_height = Some(MAX_INPUT_HEIGHT);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    limits
}

fn is_supported_input_format(format: ImageFormat) -> bool {
    matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP | ImageFormat::Avif
    )
}

fn validate_header_and_format(bytes: &[u8]) -> Result<(ImageFormat, u32, u32), ImageError> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let format = reader.format().ok_or_else(|| {
        ImageError::Unsupported(UnsupportedError::from_format_and_kind(
            image::error::ImageFormatHint::Unknown,
            UnsupportedErrorKind::Format(image::error::ImageFormatHint::Unknown),
        ))
    })?;

    if !is_supported_input_format(format) {
        return Err(ImageError::Unsupported(
            UnsupportedError::from_format_and_kind(
                format.into(),
                UnsupportedErrorKind::Format(format.into()),
            ),
        ));
    }

    reader.limits(decoder_limits());
    let (width, height) = reader.into_dimensions()?;
    validate_dimensions(width, height)?;

    Ok((format, width, height))
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), ImageError> {
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    if width == 0
        || height == 0
        || width > MAX_INPUT_WIDTH
        || height > MAX_INPUT_HEIGHT
        || pixels > MAX_INPUT_PIXELS
    {
        return Err(ImageError::Limits(LimitError::from_kind(
            LimitErrorKind::DimensionError,
        )));
    }
    Ok(())
}

fn decode_bounded(bytes: &[u8], format: ImageFormat) -> Result<DynamicImage, ImageError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(decoder_limits());
    reader.decode()
}

/// Computes target dimensions preserving aspect ratio so neither side exceeds `max_dim`,
/// matching `DynamicImage::resize` / `DynamicImage::thumbnail`.
fn fit_dimensions(width: u32, height: u32, max_dim: u32) -> (u32, u32) {
    if width <= max_dim && height <= max_dim {
        return (width, height);
    }
    let ratio = f64::from(max_dim) / f64::from(width.max(height));
    let new_w = (f64::from(width) * ratio).round().max(1.0) as u32;
    let new_h = (f64::from(height) * ratio).round().max(1.0) as u32;
    (new_w.min(max_dim), new_h.min(max_dim))
}

/// Converts JPG/PNG/WebP images to resized AVIF (max 1280px) using bounded
/// memory and single-threaded AVIF encoding. Valid AVIF inputs are returned
/// without re-encoding or copying.
pub(crate) fn convert_to_avif(bytes: Vec<u8>) -> Result<Vec<u8>, ImageError> {
    let (input_format, width, height) = validate_header_and_format(&bytes)?;

    if input_format == ImageFormat::Avif {
        return Ok(bytes);
    }

    let original = decode_bounded(&bytes, input_format)?;
    // Release the compressed input buffer before resizing and AVIF encoding.
    drop(bytes);

    let needs_resize = width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION;
    let (dst_w, dst_h) = fit_dimensions(width, height, MAX_IMAGE_DIMENSION);

    let mut output = Cursor::new(Vec::new());
    let encoder = AvifEncoder::new_with_speed_quality(&mut output, AVIF_SPEED, AVIF_QUALITY)
        .with_num_threads(Some(AVIF_ENCODE_THREADS));

    match original {
        DynamicImage::ImageRgb8(rgb) => {
            let final_rgb = if needs_resize {
                let resized = imageops::resize(&rgb, dst_w, dst_h, FilterType::Lanczos3);
                drop(rgb);
                resized
            } else {
                rgb
            };
            let (out_w, out_h) = final_rgb.dimensions();
            encoder.write_image(final_rgb.as_raw(), out_w, out_h, ExtendedColorType::Rgb8)?;
        }
        other => {
            let rgba = other.into_rgba8();
            let final_rgba = if needs_resize {
                let resized = imageops::resize(&rgba, dst_w, dst_h, FilterType::Lanczos3);
                drop(rgba);
                resized
            } else {
                rgba
            };
            let (out_w, out_h) = final_rgba.dimensions();
            encoder.write_image(final_rgba.as_raw(), out_w, out_h, ExtendedColorType::Rgba8)?;
        }
    }

    Ok(output.into_inner())
}

/// Instagram accepts JPEG. Fits the picture into a 1080x1080 white square while
/// keeping decoded allocations bounded and avoiding an extra RGBA canvas copy.
pub(crate) fn convert_to_instagram_jpeg(bytes: &[u8]) -> Result<Vec<u8>, ImageError> {
    let (input_format, width, height) = validate_header_and_format(bytes)?;
    let original = decode_bounded(bytes, input_format)?;
    let (thumb_w, thumb_h) = fit_dimensions(width, height, INSTAGRAM_DIMENSION);

    let mut square = RgbImage::from_pixel(
        INSTAGRAM_DIMENSION,
        INSTAGRAM_DIMENSION,
        Rgb([255, 255, 255]),
    );
    let offset_x = (INSTAGRAM_DIMENSION - thumb_w) / 2;
    let offset_y = (INSTAGRAM_DIMENSION - thumb_h) / 2;

    match original {
        DynamicImage::ImageRgb8(rgb) => {
            let thumb = if width > INSTAGRAM_DIMENSION || height > INSTAGRAM_DIMENSION {
                let resized = imageops::thumbnail(&rgb, thumb_w, thumb_h);
                drop(rgb);
                resized
            } else {
                rgb
            };
            for (x, y, pixel) in thumb.enumerate_pixels() {
                square.put_pixel(offset_x + x, offset_y + y, *pixel);
            }
        }
        other => {
            let rgba = other.into_rgba8();
            let thumb = if width > INSTAGRAM_DIMENSION || height > INSTAGRAM_DIMENSION {
                let resized = imageops::thumbnail(&rgba, thumb_w, thumb_h);
                drop(rgba);
                resized
            } else {
                rgba
            };
            for (x, y, pixel) in thumb.enumerate_pixels() {
                let alpha = u16::from(pixel[3]);
                let inv = 255 - alpha;
                let r = ((u16::from(pixel[0]) * alpha + 255 * inv + 127) / 255) as u8;
                let g = ((u16::from(pixel[1]) * alpha + 255 * inv + 127) / 255) as u8;
                let b = ((u16::from(pixel[2]) * alpha + 255 * inv + 127) / 255) as u8;
                square.put_pixel(offset_x + x, offset_y + y, Rgb([r, g, b]));
            }
        }
    }

    let mut output = Cursor::new(Vec::new());
    let mut encoder = JpegEncoder::new_with_quality(&mut output, 85);
    encoder.encode_image(&DynamicImage::ImageRgb8(square))?;

    Ok(output.into_inner())
}

/// Runs CPU-intensive AVIF conversion on a blocking thread with unified error handling.
pub(crate) async fn convert_to_avif_blocking(
    raw_bytes: Vec<u8>,
    context: &str,
    bad_request_message: &str,
) -> ApiResult<Vec<u8>> {
    tokio::task::spawn_blocking(move || convert_to_avif(raw_bytes))
        .await
        .map_err(|err| {
            error!(context, error = %err, "Image conversion task panicked");
            ApiError::InternalServerError
        })?
        .map_err(|err| {
            error!(context, error = %err, "Could not convert image to AVIF");
            ApiError::BadRequest(bad_request_message.to_owned())
        })
}
