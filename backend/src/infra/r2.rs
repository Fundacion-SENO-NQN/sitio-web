use crate::{
    config::{optional_trimmed_env, required_env},
    constants::media::MAX_GET_OBJECT_BYTES,
};
use aws_config::BehaviorVersion;
use aws_sdk_s3::{
    Client,
    config::{Builder as S3ConfigBuilder, Credentials, Region},
    primitives::ByteStream,
};
use bytes::Bytes;
use futures_core::Stream;
use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};

pub(crate) type R2Result<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub(crate) struct R2ByteStream {
    inner: ByteStream,
    bytes_read: usize,
    max_bytes: usize,
}

impl Stream for R2ByteStream {
    type Item = Result<Bytes, io::Error>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match Pin::new(&mut self.inner).poll_next(cx) {
            Poll::Ready(Some(Ok(chunk))) => {
                let next_total = self.bytes_read.saturating_add(chunk.len());
                if next_total > self.max_bytes {
                    return Poll::Ready(Some(Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "File size exceeds 15MB limit",
                    ))));
                }
                self.bytes_read = next_total;
                Poll::Ready(Some(Ok(chunk)))
            }
            Poll::Ready(Some(Err(err))) => Poll::Ready(Some(Err(io::Error::other(err)))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

pub(crate) struct R2ObjectStream {
    pub(crate) stream: R2ByteStream,
    pub(crate) content_length: Option<u64>,
}

#[derive(Clone)]
pub(crate) struct R2Storage {
    client: Client,
    bucket: String,
}

impl R2Storage {
    pub(crate) async fn from_env() -> R2Result<Self> {
        let account_id = required_env("R2_ACCOUNT_ID")?;
        let access_key_id = required_env("R2_ACCESS_KEY_ID")?;
        let secret_access_key = required_env("R2_SECRET_ACCESS_KEY")?;
        let bucket = required_env("R2_BUCKET")?;

        let (endpoint, force_path_style) = match optional_trimmed_env("R2_ENDPOINT_URL") {
            Some(url) => {
                let path_style = url.starts_with("http://");
                (url, path_style)
            }
            None => (
                format!("https://{account_id}.r2.cloudflarestorage.com"),
                false,
            ),
        };

        let credentials = Credentials::new(
            access_key_id,
            secret_access_key,
            None,
            None,
            "cloudflare-r2",
        );

        let sdk_config = aws_config::defaults(BehaviorVersion::latest())
            .endpoint_url(endpoint)
            .region(Region::new("auto"))
            .credentials_provider(credentials)
            .load()
            .await;

        let s3_config = S3ConfigBuilder::from(&sdk_config)
            .force_path_style(force_path_style)
            .build();

        let client = Client::from_conf(s3_config);

        Ok(Self { client, bucket })
    }

    pub(crate) async fn upload_avif(&self, key: &str, bytes: Vec<u8>) -> R2Result<()> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(ByteStream::from(bytes))
            .content_type("image/avif")
            .content_disposition("inline")
            // Prevent the browser from indefinitely showing the old image
            // when the same key is overwritten.
            .cache_control("public, max-age=0, must-revalidate")
            .send()
            .await?;

        Ok(())
    }

    pub(crate) async fn get_object_stream(&self, key: &str) -> R2Result<R2ObjectStream> {
        let response = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await?;

        let content_length = response
            .content_length()
            .and_then(|len| u64::try_from(len).ok());

        if let Some(len) = content_length
            && len > MAX_GET_OBJECT_BYTES as u64
        {
            return Err("File size exceeds 15MB limit".into());
        }

        Ok(R2ObjectStream {
            stream: R2ByteStream {
                inner: response.body,
                bytes_read: 0,
                max_bytes: MAX_GET_OBJECT_BYTES,
            },
            content_length,
        })
    }

    pub(crate) async fn upload_jpeg(&self, key: &str, bytes: Vec<u8>) -> R2Result<()> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(ByteStream::from(bytes))
            .content_type("image/jpeg")
            .content_disposition("inline")
            .cache_control("public, max-age=3600")
            .send()
            .await?;
        Ok(())
    }

    pub(crate) async fn delete_object(&self, key: &str) -> R2Result<()> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await?;

        Ok(())
    }

    pub(crate) async fn delete_objects(&self, keys: &[String]) -> R2Result<()> {
        if keys.is_empty() {
            return Ok(());
        }

        let objects = keys
            .iter()
            .map(|key| {
                aws_sdk_s3::types::ObjectIdentifier::builder()
                    .key(key)
                    .build()
            })
            .collect::<Result<Vec<_>, _>>()?;

        let delete = aws_sdk_s3::types::Delete::builder()
            .set_objects(Some(objects))
            .build()?;

        self.client
            .delete_objects()
            .bucket(&self.bucket)
            .delete(delete)
            .send()
            .await?;

        Ok(())
    }

    pub(crate) async fn upload_svg(&self, key: &str, svg: Vec<u8>) -> R2Result<()> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(ByteStream::from(svg))
            .content_type("image/svg+xml; charset=utf-8")
            .cache_control("public, max-age=31536000, immutable")
            .send()
            .await?;

        Ok(())
    }
}
