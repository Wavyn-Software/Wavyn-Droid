//! The API of Android (/api/android): what is installed, installing it, the profiles, and starting and stopping them.

use std::collections::HashMap;

use axum::Router;
use axum::extract::Path;
use axum::response::Response;
use axum::routing::{delete, get, post};
use serde::Deserialize;
use serde_json::{Value, json};

use super::catalog::{EMULATOR, PLATFORM_TOOLS};
use super::{catalog, emulator, profiles, sdk, system};
use crate::server::api::{DONE, answer};

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/api/android", get(status))
        .route("/api/android/catalog", get(images))
        .route("/api/android/install", post(install).delete(cancel))
        .route("/api/android/profiles", post(create))
        .route("/api/android/profiles/{id}", delete(remove))
        .route("/api/android/profiles/{id}/start", post(start))
        .route("/api/android/profiles/{id}/stop", post(stop))
}

async fn status() -> Response {
    let (total, free) = system::memory();
    answer(profiles::all().map(|list| {
        let list: Vec<Value> = list
            .into_iter()
            .map(|profile| {
                let (phase, error) = emulator::status(&profile.id);
                let mut value = json!(profile);
                value["phase"] = json!(phase);
                value["error"] = json!(error);
                value
            })
            .collect();
        json!({
            "sdk": {
                "path": sdk::root(),
                "emulator": sdk::revision(EMULATOR),
                "adb": sdk::revision(PLATFORM_TOOLS),
            },
            "memory": { "total": total, "free": free },
            "install": sdk::install_state(),
            "profiles": list,
        })
    }))
}

/// The versions of Android that can be installed, the newest first, with what each one would download, and the licenses.
async fn images() -> Response {
    let list = async {
        let catalog = catalog::get().await?;
        let mut images = Vec::new();
        for package in catalog.packages.values() {
            let Some(image) = catalog::parse_image(&package.path) else {
                continue;
            };
            let missing = sdk::missing(&catalog, &package.path)?;
            let mut licenses: Vec<&str> = missing.iter().map(|p| p.license.as_str()).collect();
            licenses.sort_unstable();
            licenses.dedup();
            images.push((
                image.api,
                json!({
                    "path": package.path,
                    "api": image.api,
                    "kind": image.kind,
                    "installed": sdk::has_image(&package.path),
                    "download": missing.iter().map(|p| p.size).sum::<u64>(),
                    "licenses": licenses,
                }),
            ));
        }
        images.sort_by_key(|(api, image)| (std::cmp::Reverse(*api), image["path"].to_string()));
        let images: Vec<Value> = images.into_iter().map(|(_, image)| image).collect();
        Ok(json!({ "images": images, "licenses": catalog.licenses }))
    };
    answer(list.await)
}

#[derive(Deserialize)]
struct InstallRequest {
    image: String,
    /// The licenses accepted: their id and the hash of the text shown.
    #[serde(default)]
    licenses: HashMap<String, String>,
}

async fn install(axum::Json(request): axum::Json<InstallRequest>) -> Response {
    answer(
        sdk::install(&request.image, &request.licenses)
            .await
            .map(DONE),
    )
}

async fn cancel() -> Response {
    sdk::cancel();
    answer(Ok(DONE(())))
}

async fn create(axum::Json(options): axum::Json<profiles::Options>) -> Response {
    answer(profiles::create(options).map(|profile| json!(profile)))
}

async fn remove(Path(id): Path<String>) -> Response {
    let result = match emulator::status(&id) {
        (Some(_), _) => Err(anyhow::anyhow!("Cierra ese Android antes de borrarlo.")),
        _ => profiles::delete(&id),
    };
    answer(result.map(DONE))
}

async fn start(Path(id): Path<String>) -> Response {
    let result = if sdk::installing() {
        Err(anyhow::anyhow!("Espera a que termine la instalación."))
    } else {
        emulator::start(&id).await
    };
    answer(result.map(DONE))
}

async fn stop(Path(id): Path<String>) -> Response {
    answer(emulator::stop(&id).map(DONE))
}
