use crate::{
    constants::avif::{
        AVIF_ENCODE_THREADS, AVIF_QUALITY, AVIF_SPEED, INSTAGRAM_DIMENSION,
        MAX_AVIF_PASSTHROUGH_BYTES, MAX_DECODE_ALLOC_BYTES, MAX_IMAGE_DIMENSION, MAX_INPUT_HEIGHT,
        MAX_INPUT_PIXELS, MAX_INPUT_WIDTH,
    },
    error::{ApiError, ApiResult},
};
use dav1d::{Decoder as Dav1dDecoder, Error as Dav1dError, Settings as Dav1dSettings};
use fast_image_resize::{
    FilterType as FirFilterType, MulDiv, PixelType, ResizeAlg, ResizeOptions, Resizer,
    images::{Image as FirImage, ImageRef as FirImageRef},
};
use image::{
    DynamicImage, ExtendedColorType, ImageEncoder, ImageError, ImageFormat, ImageReader, Limits,
    Rgb, RgbImage, RgbaImage,
    codecs::{avif::AvifEncoder, jpeg::JpegEncoder},
    error::{
        DecodingError, ImageFormatHint, LimitError, LimitErrorKind, UnsupportedError,
        UnsupportedErrorKind,
    },
    imageops,
};
use mp4parse::{ParseStrictness, read_avif};
use std::io::Cursor;
use tracing::error;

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

fn avif_decode_error(err: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> ImageError {
    ImageError::Decoding(DecodingError::new(
        ImageFormatHint::Exact(ImageFormat::Avif),
        err,
    ))
}

fn dimension_limit_error() -> ImageError {
    ImageError::Limits(LimitError::from_kind(LimitErrorKind::DimensionError))
}

/// Walks ISOBMFF child boxes within `slice`, yielding `(box_type, payload)`.
fn next_isobmff_box(slice: &[u8]) -> Option<([u8; 4], &[u8], &[u8])> {
    if slice.len() < 8 {
        return None;
    }

    let size32 = u32::from_be_bytes(slice[0..4].try_into().ok()?);
    let box_type: [u8; 4] = slice[4..8].try_into().ok()?;

    let (header_len, box_len) = match size32 {
        0 => (8usize, slice.len()),
        1 => {
            if slice.len() < 16 {
                return None;
            }
            let size64 = u64::from_be_bytes(slice[8..16].try_into().ok()?);
            let box_len = usize::try_from(size64).ok()?;
            (16usize, box_len)
        }
        other => (8usize, other as usize),
    };

    if box_len < header_len || box_len > slice.len() {
        return None;
    }

    let payload = &slice[header_len..box_len];
    let rest = &slice[box_len..];
    Some((box_type, payload, rest))
}

/// Pre-validates `ispe` (Image Spatial Extents) boxes inside `meta -> iprp -> ipco`
/// without invoking `libdav1d`, blocking oversized AVIF containers before decoding.
fn validate_avif_ispe_boxes(mut bytes: &[u8]) -> Result<(), ImageError> {
    while let Some((box_type, payload, rest)) = next_isobmff_box(bytes) {
        bytes = rest;
        if &box_type != b"meta" || payload.len() < 4 {
            continue;
        }
        // `meta` is a FullBox: skip 4-byte version + flags.
        let mut meta_children = &payload[4..];
        while let Some((meta_type, meta_payload, meta_rest)) = next_isobmff_box(meta_children) {
            meta_children = meta_rest;
            if &meta_type != b"iprp" {
                continue;
            }
            let mut iprp_children = meta_payload;
            while let Some((iprp_type, iprp_payload, iprp_rest)) = next_isobmff_box(iprp_children) {
                iprp_children = iprp_rest;
                if &iprp_type != b"ipco" {
                    continue;
                }
                let mut ipco_children = iprp_payload;
                while let Some((prop_type, prop_payload, prop_rest)) =
                    next_isobmff_box(ipco_children)
                {
                    ipco_children = prop_rest;
                    if &prop_type == b"ispe" && prop_payload.len() >= 12 {
                        // `ispe` is a FullBox: 4-byte version/flags + u32 width + u32 height.
                        let width = u32::from_be_bytes(
                            prop_payload[4..8].try_into().map_err(|_| dimension_limit_error())?,
                        );
                        let height = u32::from_be_bytes(
                            prop_payload[8..12]
                                .try_into()
                                .map_err(|_| dimension_limit_error())?,
                        );
                        validate_dimensions(width, height)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Probes an AV1 bitstream with `libdav1d` bounded by `frame_size_limit` and a single thread,
/// preventing decompression bombs even when container `ispe` metadata is forged.
fn probe_avif_stream_dimensions(coded: &[u8]) -> Result<(u32, u32), ImageError> {
    if coded.is_empty() {
        return Err(avif_decode_error("AVIF item has no coded bitstream"));
    }

    let mut settings = Dav1dSettings::new();
    settings.set_n_threads(1);
    settings.set_max_frame_delay(1);
    settings.set_frame_size_limit(MAX_INPUT_PIXELS as u32);

    let mut decoder = Dav1dDecoder::with_settings(&settings).map_err(avif_decode_error)?;
    decoder
        .send_data(coded.to_vec(), None, None, None)
        .map_err(|err| match err {
            Dav1dError::InvalidArgument | Dav1dError::NotEnoughMemory => dimension_limit_error(),
            other => avif_decode_error(other),
        })?;

    let picture = loop {
        match decoder.get_picture() {
            Ok(pic) => break pic,
            Err(Dav1dError::Again) => match decoder.send_pending_data() {
                Ok(()) | Err(Dav1dError::Again) => {}
                Err(Dav1dError::InvalidArgument | Dav1dError::NotEnoughMemory) => {
                    return Err(dimension_limit_error());
                }
                Err(other) => return Err(avif_decode_error(other)),
            },
            Err(Dav1dError::InvalidArgument | Dav1dError::NotEnoughMemory) => {
                return Err(dimension_limit_error());
            }
            Err(other) => return Err(avif_decode_error(other)),
        }
    };

    let width = picture.width();
    let height = picture.height();
    drop(picture);
    drop(decoder);

    validate_dimensions(width, height)?;
    Ok((width, height))
}

fn validate_avif_header_and_stream(bytes: &[u8]) -> Result<(u32, u32), ImageError> {
    validate_avif_ispe_boxes(bytes)?;

    let ctx = read_avif(&mut Cursor::new(bytes), ParseStrictness::Normal).map_err(avif_decode_error)?;
    let primary_coded = ctx
        .primary_item_coded_data()
        .filter(|data| !data.is_empty())
        .ok_or_else(|| avif_decode_error("AVIF missing primary coded image"))?;

    let (width, height) = probe_avif_stream_dimensions(primary_coded)?;

    if let Some(alpha_coded) = ctx.alpha_item_coded_data().filter(|data| !data.is_empty()) {
        probe_avif_stream_dimensions(alpha_coded)?;
    }

    Ok((width, height))
}

fn validate_header_and_format(bytes: &[u8]) -> Result<(ImageFormat, u32, u32), ImageError> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let format = reader.format().ok_or_else(|| {
        ImageError::Unsupported(UnsupportedError::from_format_and_kind(
            ImageFormatHint::Unknown,
            UnsupportedErrorKind::Format(ImageFormatHint::Unknown),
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

    if format == ImageFormat::Avif {
        let (width, height) = validate_avif_header_and_stream(bytes)?;
        return Ok((format, width, height));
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
        return Err(dimension_limit_error());
    }
    Ok(())
}

fn decode_bounded(bytes: &[u8], format: ImageFormat) -> Result<DynamicImage, ImageError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(decoder_limits());
    reader.decode()
}

/// Resizes an `RgbImage` directly in `u8` using SIMD (`fast_image_resize`),
/// avoiding `image::imageops::resize`'s intermediate `Rgba32FImage` (16 B/px) buffer.
fn resize_rgb8_u8(rgb: RgbImage, dst_w: u32, dst_h: u32) -> Result<RgbImage, ImageError> {
    let (src_w, src_h) = rgb.dimensions();
    let src_image = FirImageRef::new(src_w, src_h, rgb.as_raw(), PixelType::U8x3)
        .map_err(|err| ImageError::Decoding(DecodingError::new(ImageFormatHint::Unknown, err)))?;
    let mut dst_image = FirImage::new(dst_w, dst_h, PixelType::U8x3);

    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FirFilterType::Lanczos3));
    let mut resizer = Resizer::new();
    resizer
        .resize(&src_image, &mut dst_image, &options)
        .map_err(|err| ImageError::Decoding(DecodingError::new(ImageFormatHint::Unknown, err)))?;

    drop(resizer);
    drop(rgb);

    RgbImage::from_raw(dst_w, dst_h, dst_image.into_vec()).ok_or_else(dimension_limit_error)
}

/// Resizes an `RgbaImage` directly in `u8` using SIMD (`fast_image_resize`).
/// Premultiplies alpha in-place on the owned source buffer so `Resizer` does not
/// allocate a duplicate full-resolution `alpha_buffer`.
fn resize_rgba8_u8(rgba: RgbaImage, dst_w: u32, dst_h: u32) -> Result<RgbaImage, ImageError> {
    let (src_w, src_h) = rgba.dimensions();
    let mut src_image = FirImage::from_vec_u8(src_w, src_h, rgba.into_raw(), PixelType::U8x4)
        .map_err(|err| ImageError::Decoding(DecodingError::new(ImageFormatHint::Unknown, err)))?;

    let mul_div = MulDiv::default();
    mul_div
        .multiply_alpha_inplace(&mut src_image)
        .map_err(|err| ImageError::Decoding(DecodingError::new(ImageFormatHint::Unknown, err)))?;

    let mut dst_image = FirImage::new(dst_w, dst_h, PixelType::U8x4);
    let options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FirFilterType::Lanczos3))
        .use_alpha(false);
    let mut resizer = Resizer::new();
    resizer
        .resize(&src_image, &mut dst_image, &options)
        .map_err(|err| ImageError::Decoding(DecodingError::new(ImageFormatHint::Unknown, err)))?;

    drop(resizer);
    drop(src_image);

    mul_div
        .divide_alpha_inplace(&mut dst_image)
        .map_err(|err| ImageError::Decoding(DecodingError::new(ImageFormatHint::Unknown, err)))?;

    RgbaImage::from_raw(dst_w, dst_h, dst_image.into_vec()).ok_or_else(dimension_limit_error)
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

/// Converts JPG/PNG/WebP (and oversized AVIF) images to resized AVIF (max 1280px)
/// using bounded memory, u8 SIMD resizing, and single-threaded AVIF encoding.
/// Compact valid AVIF inputs (<= 1280px and <= 2 MiB) are returned without re-encoding.
pub(crate) fn convert_to_avif(bytes: Vec<u8>) -> Result<Vec<u8>, ImageError> {
    let (input_format, width, height) = validate_header_and_format(&bytes)?;

    if input_format == ImageFormat::Avif
        && width <= MAX_IMAGE_DIMENSION
        && height <= MAX_IMAGE_DIMENSION
        && bytes.len() <= MAX_AVIF_PASSTHROUGH_BYTES
    {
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
                resize_rgb8_u8(rgb, dst_w, dst_h)?
            } else {
                rgb
            };
            let (out_w, out_h) = final_rgb.dimensions();
            encoder.write_image(final_rgb.as_raw(), out_w, out_h, ExtendedColorType::Rgb8)?;
        }
        other => {
            let rgba = other.into_rgba8();
            let final_rgba = if needs_resize {
                resize_rgba8_u8(rgba, dst_w, dst_h)?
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
