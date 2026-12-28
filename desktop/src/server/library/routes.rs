//! The API of the library (/api/library).

use crate::i18n::tr;
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Query};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;

use super::import::{self, Incoming};
use super::{store, updates};
use crate::server::android;
use crate::server::api::{DONE, answer};

const MAX_UPLOAD: u64 = 16 * 1024 * 1024 * 1024;

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/api/library", get(list))
        .route("/api/library/import", post(add))
        .route("/api/library/updates", post(check_updates))
        .route("/api/library/{package}", delete(remove))
        .route("/api/library/{package}/icon", get(icon))
        .route("/api/library/{package}/history", get(history))
}

async fn list() -> Response {
    let result = || {
        let updates = updates::found()?;
        let mut list = Vec::new();
        for app in store::all()? {
            let mut value = json!(app);
            value["update"] = json!(updates.get(&app.package));
            list.push(value);
        }
        Ok(json!(list))
    };
    answer(result())
}

async fn check_updates() -> Response {
    answer(updates::check().await.map(DONE))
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
            anyhow::ensure!(size <= MAX_UPLOAD, tr!("droid.desktop.library.tooBig"));
            target.write_all(&chunk).await?;
        }
        target.flush().await?;
        drop(target);
        let (app, outcome) =
            tokio::task::spawn_blocking(move || import::import(&incoming, "file")).await??;
        Ok(json!({ "app": app, "outcome": outcome }))
    };
    let result: anyhow::Result<Value> = result.await;
    if let Err(e) = &result {
        tracing::warn!("[Library] {}: {e:#}", file.name);
    }
    answer(result)
}

async fn remove(Path(package): Path<String>) -> Response {
    let name = package.clone();
    let result = tokio::task::spawn_blocking(move || import::remove(&package)).await;
    if matches!(result, Ok(Ok(()))) {
        tokio::spawn(async move { android::removed(&name).await });
    }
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
        Some(b'<') => "image/svg+xml",
        _ => "image/webp",
    };
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            // An SVG opened as a page can only draw
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; img-src data:",
            ),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        data,
    )
        .into_response()
}
