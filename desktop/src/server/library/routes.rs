//! The API of the library (/api/library).

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Query};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use futures_util::StreamExt;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;

use super::import::{self, Incoming};
use super::{downloads, store, updates};
use crate::server::android::catalog::ImageKind;
use crate::server::api::{DONE, answer};

const MAX_UPLOAD: u64 = 16 * 1024 * 1024 * 1024;

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/api/library", get(list))
        .route("/api/library/import", post(add))
        .route("/api/library/updates", post(check_updates))
        .route("/api/downloads", get(download_list))
        .route(
            "/api/downloads/{package}",
            axum::routing::delete(download_cancel),
        )
        .route(
            "/api/library/{package}",
            axum::routing::patch(change).delete(remove),
        )
        .route("/api/library/{package}/icon", get(icon))
        .route("/api/library/{package}/history", get(history))
}

async fn list() -> Response {
    let result = || {
        let mut list = Vec::new();
        for app in store::all()? {
            let update = updates::available(&app)?;
            let mut value = json!(app);
            value["update"] = json!(update);
            list.push(value);
        }
        Ok(json!(list))
    };
    answer(result())
}

/// Now, even if it was done a while ago.
async fn check_updates() -> Response {
    answer(updates::check(true).await.map(DONE))
}

async fn download_list() -> Response {
    answer(Ok(json!(downloads::all())))
}

async fn download_cancel(Path(package): Path<String>) -> Response {
    downloads::cancel(&package);
    answer(Ok(DONE(())))
}

#[derive(Deserialize)]
struct FileName {
    #[serde(default)]
    name: String,
}

/// The body is the file as it is: it goes to the disk as it arrives.
async fn add(Query(file): Query<FileName>, body: Body) -> Response {
    let result = async {
        let incoming = Incoming::new()?;
        let mut target = tokio::fs::File::create(incoming.file()).await?;
        let mut stream = body.into_data_stream();
        let mut size = 0;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            size += chunk.len() as u64;
            anyhow::ensure!(size <= MAX_UPLOAD, "El archivo es demasiado grande.");
            target.write_all(&chunk).await?;
        }
        target.flush().await?;
        drop(target);
        let (app, outcome) =
            tokio::task::spawn_blocking(move || import::import(&incoming, "file", None)).await??;
        Ok(json!({ "app": app, "outcome": outcome }))
    };
    let result: anyhow::Result<Value> = result.await;
    if let Err(e) = &result {
        tracing::warn!("[Library] {}: {e:#}", file.name);
    }
    answer(result)
}

/// Missing (nothing changes) is not the same as null (the recommended one).
fn some<'de, D: Deserializer<'de>>(value: D) -> Result<Option<Option<ImageKind>>, D::Error> {
    Deserialize::deserialize(value).map(Some)
}

#[derive(Deserialize)]
struct Change {
    auto_update: Option<bool>,
    #[serde(default, deserialize_with = "some")]
    kind: Option<Option<ImageKind>>,
}

async fn change(Path(package): Path<String>, axum::Json(change): axum::Json<Change>) -> Response {
    let result = || {
        store::get(&package)?;
        if let Some(enabled) = change.auto_update {
            store::set_auto_update(&package, enabled)?;
        }
        if let Some(kind) = change.kind {
            store::set_kind(&package, kind)?;
        }
        Ok(json!(store::get(&package)?))
    };
    answer(result())
}

async fn remove(Path(package): Path<String>) -> Response {
    let result = tokio::task::spawn_blocking(move || import::remove(&package)).await;
    answer(result.map_err(Into::into).flatten().map(DONE))
}

async fn history(Path(package): Path<String>) -> Response {
    answer(
        store::history(&package)
            .map(|list| json!(list))
            .map_err(Into::into),
    )
}

/// The page asks for it with the version in the address: it never changes.
async fn icon(Path(package): Path<String>) -> Response {
    let Some(app) = store::find(&package).ok().flatten().filter(|a| a.icon) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(data) = tokio::fs::read(app.path().join(import::ICON)).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let kind = match data.first() {
        Some(0x89) => "image/png",
        Some(0xff) => "image/jpeg",
        _ => "image/webp",
    };
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        data,
    )
        .into_response()
}
