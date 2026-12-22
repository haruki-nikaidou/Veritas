//! # `bucket_client`: the S3 bucket, as servers and agent programs reach it
//!
//! [`connect`] builds a client of an S3-compatible bucket; [`upload_file`],
//! [`upload_stream`] and [`download_file`] move a file of any size between
//! the local disk (or a stream of bytes) and one object, a part at a time;
//! [`probe`] checks a bucket can be used and [`signed_get_url`] lets a
//! browser read one object. `service_storage` holds the bucket's settings
//! for the server; a program on another machine (the torrent agent, the
//! task runner) is given its own key and reads them from its command line
//! ([`BucketArgs`], feature `cli`).
//!
//! Every operation is one span, `Bucket:<operation>`, without `err`: an
//! error of `object_store` names the object's key, which holds file names.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::path::Path;
use object_store::signer::Signer;
use object_store::{ClientOptions, ObjectStore, ObjectStoreExt, RetryConfig, WriteMultipart};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_stream::StreamExt;
use uuid::Uuid;

/// The size of one part of a multipart upload; a smaller file is sent in
/// one request.
pub const PART_BYTES: usize = 16 * 1024 * 1024;

/// How much of a file is read at once.
const READ_BYTES: usize = 1024 * 1024;

/// How many parts are sent at once.
const PARTS_IN_FLIGHT: usize = 4;

/// What [`connect`] needs to reach a bucket.
#[derive(Debug, Clone)]
pub struct BucketSettings {
    /// `http://` or `https://`, without a path.
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    /// `<endpoint>/<bucket>/<key>` rather than `<bucket>.<endpoint>/<key>`.
    pub path_style: bool,
    pub access_key_id: String,
    pub secret_access_key: String,
}

/// A client of the bucket `settings` names. Nothing is sent yet.
pub fn connect(settings: &BucketSettings) -> object_store::Result<Arc<dyn ObjectStore>> {
    Ok(connect_s3(settings)?)
}

/// [`connect`] keeping the concrete client, which also signs URLs: an
/// `Arc<AmazonS3>` coerces to `Arc<dyn ObjectStore>` and to
/// `Arc<dyn Signer>`.
pub fn connect_s3(settings: &BucketSettings) -> object_store::Result<Arc<AmazonS3>> {
    let store = AmazonS3Builder::new()
        .with_endpoint(&settings.endpoint)
        .with_region(&settings.region)
        .with_bucket_name(&settings.bucket)
        .with_access_key_id(&settings.access_key_id)
        .with_secret_access_key(&settings.secret_access_key)
        .with_virtual_hosted_style_request(!settings.path_style)
        // The client options carry `allow_http`: set it on them, since
        // `with_client_options` replaces whatever the builder set before.
        .with_client_options(
            ClientOptions::new()
                .with_allow_http(settings.endpoint.starts_with("http://"))
                .with_timeout(Duration::from_secs(300))
                .with_connect_timeout(Duration::from_secs(5)),
        )
        .with_retry(RetryConfig {
            max_retries: 2,
            retry_timeout: Duration::from_secs(600),
            ..RetryConfig::default()
        })
        .build()?;
    Ok(Arc::new(store))
}

/// Why a bucket cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error(transparent)]
    Bucket(#[from] object_store::Error),
    #[error("the bucket returned other bytes than were written")]
    Mismatch,
}

/// Write, read back and delete a probe object: whether the bucket can be
/// used with these settings.
#[tracing::instrument(name = "Bucket:probe", skip_all)]
pub async fn probe(store: &dyn ObjectStore) -> Result<(), ProbeError> {
    const PROBE: &[u8] = b"veritas";
    let path = Path::from_iter(["veritas-probe".to_owned(), Uuid::now_v7().to_string()]);
    store.put(&path, PROBE.into()).await?;
    let read = store.get(&path).await?.bytes().await?;
    if read.as_ref() != PROBE {
        return Err(ProbeError::Mismatch);
    }
    Ok(store.delete(&path).await?)
}

/// A URL that lets anyone `GET` the object `path` until `expires_in` has
/// passed.
pub async fn signed_get_url(
    signer: &dyn Signer,
    path: &Path,
    expires_in: Duration,
) -> object_store::Result<String> {
    Ok(signer
        .signed_url(http::Method::GET, path, expires_in)
        .await?
        .to_string())
}

/// Why a file could not be moved.
#[derive(Debug, thiserror::Error)]
pub enum TransferError {
    #[error("reading or writing the file failed: {0}")]
    File(#[from] std::io::Error),
    #[error("the bucket failed: {0}")]
    Bucket(#[from] object_store::Error),
}

/// Upload `file` as the object `to`; the bytes sent. `moved` gets the bytes
/// moved since its last call.
#[tracing::instrument(name = "Bucket:put", skip_all)]
pub async fn upload_file(
    store: &dyn ObjectStore,
    to: &Path,
    file: &std::path::Path,
    moved: &(dyn Fn(u64) + Send + Sync),
) -> Result<u64, TransferError> {
    let mut reader = tokio::fs::File::open(file).await?;
    let size = reader.metadata().await?.len();
    if size < PART_BYTES as u64 {
        let mut body = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
        reader.read_to_end(&mut body).await?;
        let sent = body.len() as u64;
        store.put(to, body.into()).await?;
        moved(sent);
        return Ok(sent);
    }
    let upload = store.put_multipart(to).await?;
    let mut writer = WriteMultipart::new_with_chunk_size(upload, PART_BYTES);
    match write_parts(&mut reader, &mut writer, moved).await {
        Ok(sent) => {
            writer.finish().await?;
            Ok(sent)
        }
        Err(error) => {
            // The upload's own error is what the caller needs; a failed
            // abort leaves parts a lifecycle rule removes.
            let _ = writer.abort().await;
            Err(error)
        }
    }
}

/// Read `reader` to its end into `writer`; the bytes read.
async fn write_parts(
    reader: &mut tokio::fs::File,
    writer: &mut WriteMultipart,
    moved: &(dyn Fn(u64) + Send + Sync),
) -> Result<u64, TransferError> {
    let mut buffer = vec![0_u8; READ_BYTES];
    let mut sent = 0_u64;
    loop {
        let read = reader.read(&mut buffer).await?;
        if read == 0 {
            return Ok(sent);
        }
        writer.wait_for_capacity(PARTS_IN_FLIGHT).await?;
        writer.write(buffer.get(..read).unwrap_or_default());
        sent = sent.saturating_add(read as u64);
        moved(read as u64);
    }
}

/// Upload the chunks of `stream` as the object `to`, a part at a time; the
/// bytes sent. `moved` gets the bytes moved since its last call. The first
/// error of the stream aborts the upload, leaving no object.
#[tracing::instrument(name = "Bucket:put", skip_all)]
pub async fn upload_stream<S, E>(
    store: &dyn ObjectStore,
    to: &Path,
    stream: S,
    moved: &(dyn Fn(u64) + Send + Sync),
) -> Result<u64, TransferError>
where
    S: tokio_stream::Stream<Item = Result<bytes::Bytes, E>> + Unpin + Send,
    TransferError: From<E>,
{
    let upload = store.put_multipart(to).await?;
    let mut writer = WriteMultipart::new_with_chunk_size(upload, PART_BYTES);
    match write_chunks(stream, &mut writer, moved).await {
        Ok(sent) => {
            writer.finish().await?;
            Ok(sent)
        }
        Err(error) => {
            let _ = writer.abort().await;
            Err(error)
        }
    }
}

/// Write every chunk of `stream` into `writer`; the bytes written.
async fn write_chunks<S, E>(
    mut stream: S,
    writer: &mut WriteMultipart,
    moved: &(dyn Fn(u64) + Send + Sync),
) -> Result<u64, TransferError>
where
    S: tokio_stream::Stream<Item = Result<bytes::Bytes, E>> + Unpin + Send,
    TransferError: From<E>,
{
    let mut sent = 0_u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        writer.wait_for_capacity(PARTS_IN_FLIGHT).await?;
        writer.write(&chunk);
        sent = sent.saturating_add(chunk.len() as u64);
        moved(chunk.len() as u64);
    }
    Ok(sent)
}

/// Download the object `from` into the new file `file`, creating its parent
/// directories; the bytes written. A file that is there already is an
/// error; a partial file is removed.
#[tracing::instrument(name = "Bucket:get", skip_all)]
pub async fn download_file(
    store: &dyn ObjectStore,
    from: &Path,
    file: &std::path::Path,
    moved: &(dyn Fn(u64) + Send + Sync),
) -> Result<u64, TransferError> {
    if let Some(parent) = file.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let mut writer = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .await?;
    match write_object(store, from, &mut writer, moved).await {
        Ok(written) => Ok(written),
        Err(error) => {
            drop(writer);
            let _ = tokio::fs::remove_file(file).await;
            Err(error)
        }
    }
}

/// Write the object `from` into `writer`; the bytes written.
async fn write_object(
    store: &dyn ObjectStore,
    from: &Path,
    writer: &mut tokio::fs::File,
    moved: &(dyn Fn(u64) + Send + Sync),
) -> Result<u64, TransferError> {
    let mut stream = store.get(from).await?.into_stream();
    let mut written = 0_u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        writer.write_all(&chunk).await?;
        written = written.saturating_add(chunk.len() as u64);
        moved(chunk.len() as u64);
    }
    writer.flush().await?;
    writer.sync_all().await?;
    Ok(written)
}

/// The bucket's settings as command-line flags and environment variables.
#[cfg(feature = "cli")]
#[derive(Debug, Clone, clap::Args)]
pub struct BucketArgs {
    /// The bucket's endpoint, `http://` or `https://`.
    #[arg(long = "storage-endpoint", env = "STORAGE_ENDPOINT")]
    pub endpoint: Option<String>,
    #[arg(
        long = "storage-region",
        env = "STORAGE_REGION",
        default_value = "us-east-1"
    )]
    pub region: String,
    #[arg(long = "storage-bucket", env = "STORAGE_BUCKET")]
    pub bucket: Option<String>,
    /// Address the bucket as `<endpoint>/<bucket>` rather than as a host.
    #[arg(
        long = "storage-path-style",
        env = "STORAGE_PATH_STYLE",
        default_value_t = true,
        action = clap::ArgAction::Set
    )]
    pub path_style: bool,
    #[arg(long = "storage-access-key-id", env = "STORAGE_ACCESS_KEY_ID")]
    pub access_key_id: Option<String>,
    #[arg(
        long = "storage-secret-access-key",
        env = "STORAGE_SECRET_ACCESS_KEY",
        hide_env_values = true
    )]
    pub secret_access_key: Option<String>,
}

#[cfg(feature = "cli")]
impl BucketArgs {
    /// The settings, when the endpoint, bucket, key ID and secret are all set.
    pub fn settings(&self) -> Option<BucketSettings> {
        Some(BucketSettings {
            endpoint: self.endpoint.clone()?.trim_end_matches('/').to_owned(),
            region: self.region.clone(),
            bucket: self.bucket.clone()?,
            path_style: self.path_style,
            access_key_id: self.access_key_id.clone()?,
            secret_access_key: self.secret_access_key.clone()?,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::arithmetic_side_effects)]
mod tests {
    use super::*;
    use object_store::memory::InMemory;
    use std::sync::atomic::{AtomicU64, Ordering};

    async fn round_trip(size: usize) {
        let dir = std::env::temp_dir().join(Uuid::now_v7().to_string());
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let body: Vec<u8> = (0..size).map(|index| (index % 251) as u8).collect();
        let source = dir.join("source");
        tokio::fs::write(&source, &body).await.unwrap();
        let store = InMemory::new();
        let path = Path::from("a/b");

        let up = AtomicU64::new(0);
        let sent = upload_file(&store, &path, &source, &|bytes| {
            up.fetch_add(bytes, Ordering::Relaxed);
        })
        .await
        .unwrap();
        assert_eq!(sent, size as u64);
        assert_eq!(up.load(Ordering::Relaxed), size as u64);

        let target = dir.join("nested/target");
        let down = AtomicU64::new(0);
        let written = download_file(&store, &path, &target, &|bytes| {
            down.fetch_add(bytes, Ordering::Relaxed);
        })
        .await
        .unwrap();
        assert_eq!(written, size as u64);
        assert_eq!(down.load(Ordering::Relaxed), size as u64);
        assert!(tokio::fs::read(&target).await.unwrap() == body);

        tokio::fs::remove_dir_all(&dir).await.unwrap();
    }

    #[tokio::test]
    async fn a_large_file_round_trips_in_parts() {
        round_trip(40 * 1024 * 1024).await;
    }

    #[tokio::test]
    async fn an_empty_file_round_trips() {
        round_trip(0).await;
    }

    #[tokio::test]
    async fn a_stream_is_stored_as_its_concatenation() {
        let store = InMemory::new();
        let path = Path::from("streamed");
        let chunks: Vec<Result<bytes::Bytes, std::io::Error>> = vec![
            Ok(bytes::Bytes::from_static(b"ab")),
            Ok(bytes::Bytes::from_static(b"cde")),
            Ok(bytes::Bytes::from_static(b"f")),
        ];
        let up = AtomicU64::new(0);
        let sent = upload_stream(&store, &path, tokio_stream::iter(chunks), &|bytes| {
            up.fetch_add(bytes, Ordering::Relaxed);
        })
        .await
        .unwrap();
        assert_eq!(sent, 6);
        assert_eq!(up.load(Ordering::Relaxed), 6);
        let stored = store.get(&path).await.unwrap().bytes().await.unwrap();
        assert_eq!(stored.as_ref(), b"abcdef");
    }

    #[tokio::test]
    async fn a_failing_stream_leaves_no_object() {
        let store = InMemory::new();
        let path = Path::from("streamed");
        let chunks: Vec<Result<bytes::Bytes, std::io::Error>> = vec![
            Ok(bytes::Bytes::from_static(b"ab")),
            Err(std::io::Error::other("cut")),
            Ok(bytes::Bytes::from_static(b"f")),
        ];
        let sent = upload_stream(&store, &path, tokio_stream::iter(chunks), &|_| {}).await;
        assert!(matches!(sent, Err(TransferError::File(_))), "{sent:?}");
        assert!(matches!(
            store.head(&path).await,
            Err(object_store::Error::NotFound { .. })
        ));
    }
}
