use crate::error::api_error::{ApiError, ApiResult};
use axum::extract::multipart::Field;

pub const MAX_SHORT_TEXT_FIELD_BYTES: usize = 64 * 1024;
pub const MAX_LONG_TEXT_FIELD_BYTES: usize = 256 * 1024;

/// Reads a multipart file field incrementally by chunks, rejecting oversized
/// payloads before buffering the entire file and avoiding intermediate
/// `Bytes -> Vec<u8>` copies.
pub async fn read_field_bytes_limited(
    field: &mut Field<'_>,
    max_bytes: usize,
    read_error: &str,
    empty_error: &str,
    too_large_error: &str,
) -> ApiResult<Vec<u8>> {
    let mut buffer = Vec::new();

    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|_| ApiError::BadRequest(read_error.to_owned()))?
    {
        if buffer.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ApiError::BadRequest(too_large_error.to_owned()));
        }

        buffer.extend_from_slice(&chunk);
    }

    if buffer.is_empty() {
        return Err(ApiError::BadRequest(empty_error.to_owned()));
    }

    Ok(buffer)
}

/// Reads a multipart UTF-8 text field incrementally by chunks up to `max_bytes`.
pub async fn read_field_text_limited(
    field: &mut Field<'_>,
    max_bytes: usize,
    error_message: &str,
) -> ApiResult<String> {
    let mut buffer = Vec::new();

    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|_| ApiError::BadRequest(error_message.to_owned()))?
    {
        if buffer.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ApiError::BadRequest(error_message.to_owned()));
        }

        buffer.extend_from_slice(&chunk);
    }

    String::from_utf8(buffer).map_err(|_| ApiError::BadRequest(error_message.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, extract::Multipart, http::StatusCode, routing::post};
    use tokio::net::TcpListener;

    fn multipart_body(boundary: &str, field_name: &str, payload: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"{field_name}\"; filename=\"file.bin\"\r\n"
            )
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
            let data =
                read_field_bytes_limited(&mut field, 16, "read", "empty", "too large").await?;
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
}
