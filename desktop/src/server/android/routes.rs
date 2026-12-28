//! The API of Android (/api/android). Its screen is the one of QEMU (VNC), passed on through a WebSocket: any number of
//! pages can show it at once.

use crate::i18n::tr;
use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Request};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::screen::Screen;
use crate::server::api::{DONE, answer, is_own_page};

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/api/android", get(status))
        .route("/api/android/launch", post(launch))
        .route("/api/android/stop", post(stop))
        .route("/api/android/back", post(back))
        .route("/api/android/apps/{package}/screen", put(set_screen))
        .route("/api/android/screen", get(screen))
        .layer(from_fn(local_name))
}

/// Only with the name of this computer: another web could give its own name the address of this server and read it.
async fn local_name(request: Request, next: Next) -> Response {
    let host = request.headers().get(header::HOST);
    let host = host.and_then(|h| h.to_str().ok()).unwrap_or_default();
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    if !["localhost", "127.0.0.1", "[::1]"].contains(&name) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

async fn status() -> Response {
    answer(super::status().map(|status| json!(status)))
}

#[derive(Deserialize)]
struct Launch {
    package: String,
}

fn body<T: serde::de::DeserializeOwned>(body: &Bytes) -> anyhow::Result<T> {
    serde_json::from_slice(body)
        .map_err(|_| anyhow::anyhow!(tr!("droid.desktop.api.invalidRequest")))
}

async fn launch(data: Bytes) -> Response {
    let result = body::<Launch>(&data).and_then(|wanted| super::launch(&wanted.package));
    answer(result.map(DONE))
}

async fn stop() -> Response {
    super::stop().await;
    answer(Ok(DONE(())))
}

async fn back() -> Response {
    answer(super::back().await.map(DONE))
}

async fn set_screen(Path(package): Path<String>, data: Bytes) -> Response {
    let result = async { super::set_screen(&package, body::<Screen>(&data)?).await };
    answer(result.await.map(DONE))
}

async fn screen(headers: HeaderMap, socket: WebSocketUpgrade) -> Response {
    if !is_own_page(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(port) = super::screen_port() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Ok(stream) = TcpStream::connect(("127.0.0.1", port)).await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let _ = stream.set_nodelay(true);
    socket.on_upgrade(|socket| pass_on(socket, stream))
}

/// Until either side closes.
async fn pass_on(socket: WebSocket, stream: TcpStream) {
    let (mut to_page, mut from_page) = socket.split();
    let (mut from_screen, mut to_screen) = stream.into_split();
    let down = async {
        let mut buffer = vec![0; 64 * 1024];
        while let Ok(size @ 1..) = from_screen.read(&mut buffer).await {
            let data = Bytes::copy_from_slice(&buffer[..size]);
            if to_page.send(Message::Binary(data)).await.is_err() {
                break;
            }
        }
    };
    let up = async {
        while let Some(Ok(message)) = from_page.next().await {
            if let Message::Binary(data) = message
                && to_screen.write_all(&data).await.is_err()
            {
                break;
            }
        }
    };
    tokio::select! {
        () = down => {}
        () = up => {}
    }
}
