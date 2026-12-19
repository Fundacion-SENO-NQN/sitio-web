use crate::{
    constants::multipart::{MAX_TEXT_FIELDS, MAX_TOTAL_TEXT_BYTES},
    error::{ApiError, ApiResult},
    handlers::multipart::{MediaRule, MultipartForm},
    infra::multipart::{read_field_bytes_limited, read_field_text_limited},
};
use axum::{
    Router,
    extract::{DefaultBodyLimit, Multipart},
    http::StatusCode,
    routing::post,
};
use tokio::net::TcpListener;

fn multipart_body(boundary: &str, field_name: &str, payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"{field_name}\"; filename=\"file.bin\"\r\n")
            .as_bytes(),
    );
    body.extend_from_slice(b"Content-Type: application/octet-stream\r\n\r\n");
    body.extend_from_slice(payload);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

async fn upload_bytes_handler(mut multipart: Multipart) -> ApiResult<StatusCode> {
    if let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest("bad multipart".into()))?
    {
        let data = read_field_bytes_limited(&mut field, 16, "read", "empty", "too large").await?;
        assert!(data.len() <= 16);
    }
    Ok(StatusCode::OK)
}

async fn upload_text_handler(mut multipart: Multipart) -> ApiResult<String> {
    if let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest("bad multipart".into()))?
    {
        return read_field_text_limited(&mut field, 16, "invalid text").await;
    }
    Ok(String::new())
}

async fn spawn_test_app(app: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn rejects_oversized_and_empty_binary_fields() {
    let base = spawn_test_app(Router::new().route("/upload", post(upload_bytes_handler))).await;
    let client = reqwest::Client::new();
    let boundary = "BOUNDARY123";
    let ct = format!("multipart/form-data; boundary={boundary}");

    let ok = client
        .post(format!("{base}/upload"))
        .header("content-type", &ct)
        .body(multipart_body(boundary, "image", &[1u8; 16]))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);

    let too_big = client
        .post(format!("{base}/upload"))
        .header("content-type", &ct)
        .body(multipart_body(boundary, "image", &[1u8; 17]))
        .send()
        .await
        .unwrap();
    assert_eq!(too_big.status(), StatusCode::BAD_REQUEST);

    let empty = client
        .post(format!("{base}/upload"))
        .header("content-type", &ct)
        .body(multipart_body(boundary, "image", &[]))
        .send()
        .await
        .unwrap();
    assert_eq!(empty.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn rejects_oversized_and_invalid_utf8_text_fields() {
    let base = spawn_test_app(Router::new().route("/text", post(upload_text_handler))).await;
    let client = reqwest::Client::new();
    let boundary = "BOUNDARY456";
    let ct = format!("multipart/form-data; boundary={boundary}");

    let ok = client
        .post(format!("{base}/text"))
        .header("content-type", &ct)
        .body(multipart_body(boundary, "title", b"Hola SENO"))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    assert_eq!(ok.text().await.unwrap(), "Hola SENO");

    let too_big = client
        .post(format!("{base}/text"))
        .header("content-type", &ct)
        .body(multipart_body(boundary, "title", &[b'a'; 17]))
        .send()
        .await
        .unwrap();
    assert_eq!(too_big.status(), StatusCode::BAD_REQUEST);

    let bad_utf8 = client
        .post(format!("{base}/text"))
        .header("content-type", &ct)
        .body(multipart_body(boundary, "title", &[0xff, 0xfe]))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_utf8.status(), StatusCode::BAD_REQUEST);
}

fn multipart_text_fields_body(boundary: &str, fields: &[(&str, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(value);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

async fn parse_form_handler(multipart: Multipart) -> ApiResult<StatusCode> {
    let _form = MultipartForm::parse(multipart, &["long_a", "long_b", "long_c"], MediaRule::None)
        .await?;
    Ok(StatusCode::OK)
}

#[tokio::test]
async fn rejects_excess_text_fields_and_total_text_bytes_in_multipart_form() {
    let app = Router::new()
        .route("/form", post(parse_form_handler))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024));
    let base = spawn_test_app(app).await;
    let client = reqwest::Client::new();
    let boundary = "BOUNDARY_FORM";
    let ct = format!("multipart/form-data; boundary={boundary}");

    // Exactly MAX_TEXT_FIELDS small fields is allowed.
    let ok_names: Vec<String> = (0..MAX_TEXT_FIELDS).map(|i| format!("f{i}")).collect();
    let ok_pairs: Vec<(&str, &[u8])> = ok_names
        .iter()
        .map(|name| (name.as_str(), b"ok".as_slice()))
        .collect();
    let ok = client
        .post(format!("{base}/form"))
        .header("content-type", &ct)
        .body(multipart_text_fields_body(boundary, &ok_pairs))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);

    // MAX_TEXT_FIELDS + 1 fields must be rejected.
    let too_many_names: Vec<String> = (0..=MAX_TEXT_FIELDS).map(|i| format!("f{i}")).collect();
    let too_many_pairs: Vec<(&str, &[u8])> = too_many_names
        .iter()
        .map(|name| (name.as_str(), b"ok".as_slice()))
        .collect();
    let too_many = client
        .post(format!("{base}/form"))
        .header("content-type", &ct)
        .body(multipart_text_fields_body(boundary, &too_many_pairs))
        .send()
        .await
        .unwrap();
    assert_eq!(too_many.status(), StatusCode::BAD_REQUEST);

    // Accumulated text bytes exceeding MAX_TOTAL_TEXT_BYTES (512 KiB) must be rejected.
    let chunk_200k = vec![b'x'; 200 * 1024];
    assert!(chunk_200k.len() * 3 > MAX_TOTAL_TEXT_BYTES);
    let too_large_total = client
        .post(format!("{base}/form"))
        .header("content-type", &ct)
        .body(multipart_text_fields_body(
            boundary,
            &[
                ("long_a", &chunk_200k),
                ("long_b", &chunk_200k),
                ("long_c", &chunk_200k),
            ],
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(too_large_total.status(), StatusCode::BAD_REQUEST);
}
