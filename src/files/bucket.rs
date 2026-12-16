use super::{Command, LIMIT, mime, valid};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::TryStreamExt;
use object_store::{
    ObjectStore, ObjectStoreExt, PutMode, PutOptions,
    aws::{AmazonS3, AmazonS3Builder, S3CopyIfNotExists},
    path::Path,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    pub bucket: String,
    pub endpoint: String,
    region: String,
    access_key_env: String,
    secret_key_env: String,
}

impl Settings {
    pub fn connect(&self) -> AmazonS3 {
        let local = self
            .endpoint
            .strip_prefix("http://127.0.0.1:")
            .is_some_and(|p| p.parse::<u16>().is_ok());
        assert!(
            local || self.endpoint.starts_with("https://"),
            "S3 requires HTTPS outside loopback"
        );
        let secret = |name: &str| {
            std::env::var(name)
                .ok()
                .filter(|v| !v.is_empty())
                .expect("Missing S3 credential")
        };
        AmazonS3Builder::new()
            .with_bucket_name(&self.bucket)
            .with_region(&self.region)
            .with_endpoint(&self.endpoint)
            .with_allow_http(local)
            .with_access_key_id(secret(&self.access_key_env))
            .with_secret_access_key(secret(&self.secret_key_env))
            .with_copy_if_not_exists(S3CopyIfNotExists::Multipart)
            .with_virtual_hosted_style_request(false)
            .build()
            .expect("Invalid S3 configuration")
    }
}

pub(super) async fn get(store: &AmazonS3, path: &str, limit: usize) -> Option<Vec<u8>> {
    let result = store.get(&Path::from(path)).await.ok()?;
    if result.meta.size > limit as u64 {
        return None;
    }
    let mut stream = result.into_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.try_next().await.ok()? {
        if chunk.len() > limit - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk)
    }
    Some(bytes)
}

pub(super) async fn execute(store: &AmazonS3, cmd: Command) -> io::Result<Value> {
    let fail = || io::Error::other("S3 request failed");
    if !(valid(&cmd.path) || cmd.action == "list" && cmd.path.is_empty()) {
        return Err(fail());
    }
    // A move is not an atomic S3 operation. Only one CMS process may
    // mutate a dedicated bucket; serialize its writes across the copy/delete.
    static MUTATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = if cmd.action == "list" {
        None
    } else {
        Some(MUTATE.lock().await)
    };
    let path = Path::from(cmd.path.as_str());
    match cmd.action.as_str() {
        "list" => {
            let result = store
                .list_with_delimiter((!cmd.path.is_empty()).then_some(&path))
                .await
                .map_err(|_| fail())?;
            let mut items = Vec::new();
            for (key, folder) in result
                .common_prefixes
                .into_iter()
                .map(|k| (k, true))
                .chain(result.objects.into_iter().map(|m| (m.location, false)))
            {
                if let Some(name) = key.filename()
                    && valid(key.as_ref())
                    && (folder || mime(name).is_some())
                {
                    items.push(json!({"name":name,"folder":folder}));
                }
            }
            return Ok(json!({"items":items,"bucket":true}));
        }
        "upload" if mime(&cmd.path).is_some() => {
            let bytes = STANDARD.decode(cmd.data).map_err(|_| fail())?;
            if bytes.len() > LIMIT {
                return Err(fail());
            }
            store
                .put_opts(
                    &path,
                    bytes.into(),
                    PutOptions {
                        mode: PutMode::Create,
                        ..Default::default()
                    },
                )
                .await
                .map_err(|_| fail())?;
        }
        "move"
            if valid(&cmd.dest)
                && cmd.dest != cmd.path
                && mime(&cmd.path).is_some()
                && mime(&cmd.path) == mime(&cmd.dest) =>
        {
            let target = Path::from(cmd.dest.as_str());
            let before = store.head(&path).await.map_err(|_| fail())?;
            if before.size > LIMIT as u64 || before.e_tag.is_none() {
                return Err(fail());
            }
            if !matches!(
                store.head(&target).await,
                Err(object_store::Error::NotFound { .. })
            ) {
                return Err(fail());
            }
            store
                .copy_if_not_exists(&path, &target)
                .await
                .map_err(|_| fail())?;
            let copied = store.head(&target).await.map_err(|_| fail())?;
            let after = store.head(&path).await.map_err(|_| fail())?;
            if before.size != copied.size
                || before.e_tag != after.e_tag
                || before.version != after.version
            {
                return Err(fail());
            }
            store.delete(&path).await.map_err(|_| fail())?;
        }
        "delete" if mime(&cmd.path).is_some() => {
            store.delete(&path).await.map_err(|_| fail())?;
        }
        _ => return Err(fail()),
    }
    Ok(json!(true))
}
