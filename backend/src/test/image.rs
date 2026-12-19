use crate::{
    constants::avif::{MAX_IMAGE_DIMENSION, MAX_INPUT_WIDTH},
    infra::image::{convert_to_avif, convert_to_instagram_jpeg},
};
use image::{
    DynamicImage, ExtendedColorType, ImageBuffer, ImageEncoder, ImageError, ImageFormat,
    ImageReader, Rgb, Rgba,
    codecs::{avif::AvifEncoder, jpeg::JpegEncoder},
};
use std::io::Cursor;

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
    // Tiny PNG header claiming 5000x5000 = 25 MP (> 16 MP limit).
    let huge_pixels = make_png_header_only(5000, 5000);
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

fn make_isobmff_box(box_type: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
    out.extend_from_slice(box_type);
    out.extend_from_slice(payload);
    out
}

fn make_avif_with_ispe(width: u32, height: u32) -> Vec<u8> {
    let ftyp = make_isobmff_box(b"ftyp", b"avif\x00\x00\x00\x00mif1avif");

    let mut ispe_payload = Vec::with_capacity(12);
    ispe_payload.extend_from_slice(&[0u8; 4]); // FullBox version + flags
    ispe_payload.extend_from_slice(&width.to_be_bytes());
    ispe_payload.extend_from_slice(&height.to_be_bytes());
    let ispe = make_isobmff_box(b"ispe", &ispe_payload);
    let ipco = make_isobmff_box(b"ipco", &ispe);
    let iprp = make_isobmff_box(b"iprp", &ipco);

    let mut meta_payload = Vec::with_capacity(4 + iprp.len());
    meta_payload.extend_from_slice(&[0u8; 4]); // FullBox version + flags
    meta_payload.extend_from_slice(&iprp);
    let meta = make_isobmff_box(b"meta", &meta_payload);

    let mut out = Vec::with_capacity(ftyp.len() + meta.len());
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&meta);
    out
}

#[test]
fn rejects_oversized_avif_ispe_before_dav1d_decoding() {
    let bomb_avif = make_avif_with_ispe(5000, 5000);
    let err = convert_to_avif(bomb_avif.clone()).unwrap_err();
    assert!(matches!(err, ImageError::Limits(_)));

    let ig_err = convert_to_instagram_jpeg(&bomb_avif).unwrap_err();
    assert!(matches!(ig_err, ImageError::Limits(_)));
}

#[test]
fn resizes_oversized_avif_and_rgba_png_using_u8_resizer() {
    // Oversized AVIF (> 1280px) must be resized and re-encoded rather than passed through.
    let raw_rgb = ImageBuffer::from_pixel(1400, 700, Rgb([40u8, 160, 90]));
    let mut big_avif = Cursor::new(Vec::new());
    AvifEncoder::new_with_speed_quality(&mut big_avif, 10, 70)
        .with_num_threads(Some(1))
        .write_image(raw_rgb.as_raw(), 1400, 700, ExtendedColorType::Rgb8)
        .unwrap();
    let big_avif_bytes = big_avif.into_inner();

    let resized_avif = convert_to_avif(big_avif_bytes.clone()).unwrap();
    assert_ne!(resized_avif, big_avif_bytes);
    let dims = ImageReader::new(Cursor::new(&resized_avif))
        .with_guessed_format()
        .unwrap()
        .into_dimensions()
        .unwrap();
    assert_eq!(dims, (MAX_IMAGE_DIMENSION, 640));

    // Oversized RGBA PNG (> 1280px) exercises in-place alpha premultiply/divide path.
    let big_rgba_png = make_png(1600, 1000, true);
    let rgba_avif = convert_to_avif(big_rgba_png).unwrap();
    let rgba_dims = ImageReader::new(Cursor::new(&rgba_avif))
        .with_guessed_format()
        .unwrap()
        .into_dimensions()
        .unwrap();
    assert_eq!(rgba_dims, (MAX_IMAGE_DIMENSION, 800));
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
