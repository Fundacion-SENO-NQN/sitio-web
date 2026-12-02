use aws_config::BehaviorVersion;
use aws_sdk_s3::{
    Client,
    config::{Builder as S3ConfigBuilder, Credentials, Region},
    primitives::ByteStream,
};
use std::env;

pub type R2Result<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const MAX_GET_OBJECT_BYTES: usize = 15 * 1024 * 1024;

#[derive(Clone)]
pub struct R2Storage {
    client: Client,
    bucket: String,
}

impl R2Storage {
    pub async fn from_env() -> R2Result<Self> {
        let account_id = env::var("R2_ACCOUNT_ID")?;
        let access_key_id = env::var("R2_ACCESS_KEY_ID")?;
        let secret_access_key = env::var("R2_SECRET_ACCESS_KEY")?;
        let bucket = env::var("R2_BUCKET")?;

        let custom_endpoint = env::var("R2_ENDPOINT_URL")
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        let (endpoint, force_path_style) = match custom_endpoint {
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

    pub async fn upload_avif(&self, key: &str, bytes: Vec<u8>) -> R2Result<()> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(ByteStream::from(bytes))
            .content_type("image/avif")
            .content_disposition("inline")
            /*
             * Prevent the browser from indefinitely showing
             * the old image when the same key is overwritten.
             */
            .cache_control("public, max-age=0, must-revalidate")
            .send()
            .await?;

        Ok(())
    }

    pub async fn get_object(&self, key: &str) -> R2Result<Vec<u8>> {
        let mut response = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await?;

        if let Some(content_length) = response.content_length()
            && content_length as usize > MAX_GET_OBJECT_BYTES
        {
            return Err("File size exceeds 15MB limit".into());
        }

        let initial_cap = response
            .content_length()
            .and_then(|len| usize::try_from(len).ok())
            .map(|len| len.min(64 * 1024))
            .unwrap_or(0);
        let mut bytes = Vec::with_capacity(initial_cap);

        while let Some(chunk) = response.body.try_next().await? {
            if bytes.len().saturating_add(chunk.len()) > MAX_GET_OBJECT_BYTES {
                return Err("File size exceeds 15MB limit".into());
            }
            bytes.extend_from_slice(&chunk);
        }

        Ok(bytes)
    }

    pub async fn upload_jpeg(&self, key: &str, bytes: Vec<u8>) -> R2Result<()> {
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

    pub async fn delete_object(&self, key: &str) -> R2Result<()> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await?;

        Ok(())
    }

    pub async fn delete_objects(
        &self,
        keys: &[String],
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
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

    pub async fn upload_svg(
        &self,
        key: &str,
        svg: Vec<u8>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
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
