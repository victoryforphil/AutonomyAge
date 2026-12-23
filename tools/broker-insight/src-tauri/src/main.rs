#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use axum::body::Body;
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use broker_insight::Defaults;
use clap::Parser;
use include_dir::{include_dir, Dir};
use tauri::webview::NewWindowResponse;
use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};

static DIST: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../dist");
const GUIDE: &str = "https://zenoh.io/docs/manual/abstractions/";

async fn asset(uri: Uri) -> Response {
    let path = if uri.path() == "/" {
        "index.html"
    } else {
        &uri.path()[1..]
    };
    let Some(file) = DIST.get_file(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    ([
        (header::CONTENT_TYPE, mime.as_ref()),
        (header::CONTENT_SECURITY_POLICY, "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'"),
    ], Body::from(file.contents())).into_response()
}

fn main() {
    let defaults = Defaults::parse();
    tauri::Builder::default()
        .setup(|app| {
            let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
            listener.set_nonblocking(true)?;
            let url: Url = format!("http://{}", listener.local_addr()?).parse()?;
            let origin = url.origin();
            let workspace = app.path().app_data_dir()?.join("connections.json");

            tauri::async_runtime::spawn(async move {
                let listener =
                    tokio::net::TcpListener::from_std(listener).expect("adopt bridge listener");
                let router = broker_insight::router(Some(workspace), defaults)
                    .fallback(axum::routing::get(asset));
                if let Err(error) = axum::serve(listener, router).await {
                    eprintln!("Bridge stopped: {error}");
                }
            });

            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("Broker Insight")
                .background_color(tauri::window::Color(10, 10, 10, 255))
                .inner_size(1440.0, 920.0)
                .min_inner_size(420.0, 560.0)
                .on_navigation(move |url| url.origin() == origin)
                .on_new_window(|url, _| {
                    if url.as_str() == GUIDE {
                        let _ = open::that_detached(GUIDE);
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run Broker Insight");
}
