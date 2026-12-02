use image::{
    DynamicImage, ExtendedColorType, ImageEncoder, ImageError, ImageFormat, ImageReader, Limits,
    Rgb, RgbImage,
    codecs::{avif::AvifEncoder, jpeg::JpegEncoder},
    error::{LimitError, LimitErrorKind, UnsupportedError, UnsupportedErrorKind},
    imageops::{self, FilterType},
};
use std::io::Cursor;

const MAX_IMAGE_DIMENSION: u32 = 1280;
const INSTAGRAM_DIMENSION: u32 = 1080;
const AVIF_SPEED: u8 = 10;
const AVIF_QUALITY: u8 = 70;
const AVIF_ENCODE_THREADS: usize = 1;

/// Maximum input dimensions and pixel count accepted before decoding pixels.
/// 25 MP accommodates standard 12-24 MP smartphone/DSLR photos (e.g. 6000x4000)
/// while blocking decompression bombs before pixel allocation.
pub const MAX_INPUT_WIDTH: u32 = 8192;
pub const MAX_INPUT_HEIGHT: u32 = 8192;
pub const MAX_INPUT_PIXELS: u64 = 25_000_000;
pub const MAX_DECODE_ALLOC_BYTES: u64 = 100 * 1024 * 1024;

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
pub fn convert_to_avif(bytes: Vec<u8>) -> Result<Vec<u8>, ImageError> {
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
pub fn convert_to_instagram_jpeg(bytes: &[u8]) -> Result<Vec<u8>, ImageError> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    fn make_png(width: u32, height: u32, with_alpha: bool) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        if with_alpha {
            let img = ImageBuffer::from_pixel(width, height, Rgba([20u8, 120, 200, 128]));
            DynamicImage::ImageRgba8(img)
                .write_to(&mut out, ImageFormat::Png)
                .unwrap();
        } else {
            let img = ImageBuffer::from_pixel(width, height, Rgb([20u8, 120, 200]));
            DynamicImage::ImageRgb8(img)
                .write_to(&mut out, ImageFormat::Png)
                .unwrap();
        }
        out.into_inner()
    }

    fn make_jpeg(width: u32, height: u32) -> Vec<u8> {
        let img = ImageBuffer::from_pixel(width, height, Rgb([210u8, 80, 40]));
        let mut out = Cursor::new(Vec::new());
        let mut encoder = JpegEncoder::new_with_quality(&mut out, 85);
        encoder.encode_image(&DynamicImage::ImageRgb8(img)).unwrap();
        out.into_inner()
    }

    #[test]
    fn converts_jpeg_and_png_to_avif_and_roundtrips_avif_to_instagram_jpeg() {
        let jpeg = make_jpeg(1600, 900);
        let avif = convert_to_avif(jpeg).unwrap();
        assert_eq!(image::guess_format(&avif).unwrap(), ImageFormat::Avif);

        // Passing existing AVIF returns the exact same bytes after header check.
        let passthrough = convert_to_avif(avif.clone()).unwrap();
        assert_eq!(passthrough, avif);

        // Instagram JPEG from AVIF produces a valid 1080x1080 JPEG.
        let ig_jpeg = convert_to_instagram_jpeg(&avif).unwrap();
        assert_eq!(image::guess_format(&ig_jpeg).unwrap(), ImageFormat::Jpeg);
        let dims = ImageReader::new(Cursor::new(&ig_jpeg))
            .with_guessed_format()
            .unwrap()
            .into_dimensions()
            .unwrap();
        assert_eq!(dims, (1080, 1080));

        // Alpha PNG blends cleanly onto white background.
        let alpha_png = make_png(400, 200, true);
        let alpha_avif = convert_to_avif(alpha_png).unwrap();
        let alpha_ig = convert_to_instagram_jpeg(&alpha_avif).unwrap();
        let decoded = image::load_from_memory(&alpha_ig).unwrap().to_rgb8();
        assert_eq!(decoded.dimensions(), (1080, 1080));
        // Top-left margin must be pure white.
        assert_eq!(*decoded.get_pixel(0, 0), Rgb([255, 255, 255]));
    }

    fn png_crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn make_png_header_only(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::from(&b"\x89PNG\r\n\x1a\n"[..]);
        let mut ihdr = Vec::with_capacity(17);
        ihdr.extend_from_slice(b"IHDR");
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(&ihdr);
        bytes.extend_from_slice(&png_crc32(&ihdr).to_be_bytes());
        let idat = b"IDAT";
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(idat);
        bytes.extend_from_slice(&png_crc32(idat).to_be_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]);
        bytes
    }

    #[test]
    fn rejects_decompression_bomb_before_decoding() {
        // Tiny PNG header claiming 6000x6000 = 36 MP (> 25 MP limit).
        let huge_pixels = make_png_header_only(6000, 6000);
        let err = convert_to_avif(huge_pixels.clone()).unwrap_err();
        assert!(matches!(err, ImageError::Limits(_)));

        let ig_err = convert_to_instagram_jpeg(&huge_pixels).unwrap_err();
        assert!(matches!(ig_err, ImageError::Limits(_)));

        // Width exceeding MAX_INPUT_WIDTH (8192) is also rejected before decoding.
        let wide = make_png_header_only(MAX_INPUT_WIDTH + 1, 100);
        assert!(matches!(
            convert_to_avif(wide).unwrap_err(),
            ImageError::Limits(_)
        ));
    }

    #[test]
    fn rejects_unsupported_format_and_corrupt_avif() {
        let mut gif_bytes = Cursor::new(Vec::new());
        let img = ImageBuffer::from_pixel(10, 10, Rgba([0u8, 0, 0, 255]));
        DynamicImage::ImageRgba8(img)
            .write_to(&mut gif_bytes, ImageFormat::Gif)
            .unwrap();
        assert!(convert_to_avif(gif_bytes.into_inner()).is_err());

        // Fake AVIF header without valid frames must fail header validation.
        let fake_avif = b"\x00\x00\x00\x1cftypavif\x00\x00\x00\x00mif1avif".to_vec();
        assert!(convert_to_avif(fake_avif).is_err());
    }
}
