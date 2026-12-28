//! The API of the catalog (/api/catalog).

use anyhow::Context;
use axum::Router;
use axum::extract::{Path, Query};
use axum::response::Response;
use axum::routing::{get, post};
use serde::Deserialize;
use serde_json::json;

use super::{catalog, index};
use crate::server::api::{DONE, answer};
use crate::server::library::{downloads, store};

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/api/catalog", get(search))
        .route("/api/catalog/status", get(status))
        .route("/api/catalog/refresh", post(refresh))
        .route("/api/catalog/categories", get(categories))
        .route("/api/catalog/app/{package}", get(details).post(download))
}

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    text: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    page: u32,
}

async fn search(Query(query): Query<Search>) -> Response {
    answer(catalog::search(&query.text, &query.category, query.page).map(|found| json!(found)))
}

async fn status() -> Response {
    answer(Ok(json!(index::state())))
}

#[derive(Deserialize)]
struct Refresh {
    /// Even if it was checked a while ago.
    #[serde(default)]
    force: bool,
}

/// It answers when the catalog is up to date.
async fn refresh(Query(query): Query<Refresh>) -> Response {
    answer(
        index::refresh(query.force)
            .await
            .map(|()| json!(index::state())),
    )
}

async fn categories() -> Response {
    answer(catalog::categories().map(|list| json!(list)))
}

/// Of the app in the library, if it is there: only the versions of the same developer are offered.
fn certificate(package: &str) -> anyhow::Result<Option<String>> {
    Ok(store::find(package)?.map(|app| app.certificate))
}

async fn details(Path(package): Path<String>) -> Response {
    let result = || {
        let certificate = certificate(&package)?;
        catalog::details(&package, certificate.as_deref())?
            .map(|app| json!(app))
            .context("Esa aplicación no está en el catálogo.")
    };
    answer(result())
}

async fn download(Path(package): Path<String>) -> Response {
    answer(downloads::add(&package).map(DONE))
}
