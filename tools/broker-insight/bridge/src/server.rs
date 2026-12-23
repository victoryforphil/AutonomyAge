// Adapted from zmq-insight's bridge/src/lib.rs.

use std::{convert::Infallible, path::PathBuf, sync::Arc, time::Duration};

use anyhow::Result;
use axum::{
    extract::{DefaultBodyLimit, Query, State},
    http::{header, uri::Authority, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::{
    sync::{mpsc, Semaphore},
    time::{interval, Instant},
};
use tokio_stream::{wrappers::ReceiverStream, StreamExt};
use tower_http::services::ServeDir;
use vs_broker::adapters::zenoh::ZenohBrokerMessage;

use crate::{
    message::{Message, MAX_FRAME_BYTES},
    workspace::{self, is_endpoint, is_key_expr, node_key, Defaults, Workspace},
    zenoh::{self, ExchangeError, Sessions, Traffic},
};

#[derive(Clone)]
pub(crate) struct Bridge {
    sessions: Sessions,
    requests: Arc<Semaphore>,
    subscriptions: Arc<Semaphore>,
    pub(crate) workspace: Workspace,
}

/// The browser app: the bridge API plus the built frontend in `dist`.
pub fn web_app(dist: PathBuf, defaults: Defaults) -> Router {
    router(None, defaults).fallback_service(ServeDir::new(dist))
}

/// The bridge API. A workspace path saves connections and layouts on disk
/// instead of in the browser.
pub fn router(workspace_path: Option<PathBuf>, defaults: Defaults) -> Router {
    let bridge = Bridge {
        sessions: Sessions::default(),
        requests: Arc::new(Semaphore::new(32)),
        subscriptions: Arc::new(Semaphore::new(32)),
        workspace: Workspace::new(workspace_path, defaults),
    };

    Router::new()
        .route(
            "/api/health",
            get(|| async { Json(json!({"status": "ok"})) }),
        )
        .route("/api/workspace", get(workspace::load).put(workspace::save))
        .route(
            "/api/layout/{mode}",
            get(workspace::load_layout).put(workspace::save_layout),
        )
        .route("/api/request", post(request))
        .route("/api/subscribe", get(subscribe))
        .layer(DefaultBodyLimit::max(512 * 1024))
        .layer(middleware::from_fn(local_api))
        .with_state(bridge)
}

async fn local_api(request: axum::extract::Request, next: Next) -> Response {
    let headers = request.headers();
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
    else {
        return error(StatusCode::FORBIDDEN, "A local Host header is required.");
    };
    let is_local = host.parse::<Authority>().is_ok_and(|authority| {
        matches!(
            authority.host().to_ascii_lowercase().as_str(),
            "127.0.0.1" | "localhost" | "[::1]"
        )
    });
    let has_foreign_origin = headers
        .get(header::ORIGIN)
        .is_some_and(|origin| origin != format!("http://{host}").as_str());
    if !is_local
        || has_foreign_origin
        || headers
            .get("sec-fetch-site")
            .is_some_and(|site| site == "cross-site" || site == "same-site")
    {
        return error(
            StatusCode::FORBIDDEN,
            "The bridge only accepts local, same-origin requests.",
        );
    }
    next.run(request).await
}

pub(crate) fn error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({ "error": message.into() }))).into_response()
}

#[derive(Deserialize)]
struct RequestBody {
    endpoint: String,
    key: String,
    payload: String,
}

async fn request(State(bridge): State<Bridge>, Json(body): Json<RequestBody>) -> Response {
    let Some(node_key) = node_key(&body.key).filter(|_| is_endpoint(&body.endpoint)) else {
        return error(
            StatusCode::BAD_REQUEST,
            "Provide a node inbox key such as vs-broker/v1/dev/nodes/1/inbox.",
        );
    };
    if body.payload.len() > MAX_FRAME_BYTES {
        return error(StatusCode::BAD_REQUEST, "Provide at most 64 KiB of JSON.");
    }
    let execution = match serde_json::from_str(&body.payload) {
        Ok(ZenohBrokerMessage::ExecuteTask(execution)) => execution,
        Ok(_) => return error(StatusCode::BAD_REQUEST, "Only ExecuteTask can be sent."),
        Err(cause) => {
            return error(
                StatusCode::BAD_REQUEST,
                format!("Not a valid ExecuteTask message: {cause}"),
            )
        }
    };
    let Ok(_permit) = bridge.requests.try_acquire() else {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many requests are running.",
        );
    };
    let result = async {
        let session = bridge.sessions.get(&body.endpoint).await?;
        zenoh::execute(&session, node_key, execution).await
    }
    .await;
    match result {
        Ok(exchange) => Json(exchange).into_response(),
        Err(ExchangeError::NoNode) => error(
            StatusCode::GATEWAY_TIMEOUT,
            format!("No node is subscribed to {}.", body.key),
        ),
        Err(ExchangeError::NoResponse) => error(
            StatusCode::GATEWAY_TIMEOUT,
            "The request was sent, but no matching TaskResponse arrived in time.",
        ),
        Err(ExchangeError::ReplyTooLarge) => {
            error(StatusCode::BAD_GATEWAY, "Reply exceeds the 64 KiB limit.")
        }
        Err(ExchangeError::Transport(cause)) => {
            error(StatusCode::BAD_GATEWAY, format!("{cause:#}"))
        }
    }
}

#[derive(Deserialize)]
struct Subscription {
    #[serde(default)]
    endpoint: String,
    key: String,
}

async fn subscribe(
    State(bridge): State<Bridge>,
    Query(subscription): Query<Subscription>,
) -> Response {
    if !is_endpoint(&subscription.endpoint) || !is_key_expr(&subscription.key) {
        return error(
            StatusCode::BAD_REQUEST,
            "Provide a Zenoh key expression and an optional endpoint such as tcp/127.0.0.1:7447.",
        );
    }
    let Ok(permit) = bridge.subscriptions.try_acquire_owned() else {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many subscriptions are open.",
        );
    };
    let (sender, receiver) = mpsc::channel(128);
    tokio::spawn(async move {
        let _permit = permit;
        // Stop as soon as the browser disconnects, including while the session opens.
        tokio::select! {
            result = stream(&bridge.sessions, &subscription, &sender) => {
                if let Err(cause) = result {
                    emit(&sender, "notice", format!("{cause:#}")).await;
                }
            }
            _ = sender.closed() => {}
        }
    });
    Sse::new(ReceiverStream::new(receiver).map(Ok::<_, Infallible>))
        .keep_alive(KeepAlive::default())
        .into_response()
}

async fn emit(sender: &mpsc::Sender<Event>, name: &'static str, value: impl Serialize) {
    if let Ok(event) = Event::default().event(name).json_data(value) {
        // A closed channel also ends the select in `subscribe`.
        let _ = sender.send(event).await;
    }
}

async fn stream(
    sessions: &Sessions,
    subscription: &Subscription,
    sender: &mpsc::Sender<Event>,
) -> Result<()> {
    let mut status = "connecting";
    emit(sender, "status", status).await;
    let session = sessions.get(&subscription.endpoint).await?;
    let mut traffic = Traffic::subscribe(&session, &subscription.key).await?;
    let mut reported_at = Instant::now();
    let mut dropped = 0;
    let mut poll = interval(Duration::from_millis(250));
    loop {
        tokio::select! {
            sample = traffic.recv() => {
                let Some(sample) = sample else {
                    anyhow::bail!("The Zenoh session closed.");
                };
                if zenoh::sample_bytes(&sample) > MAX_FRAME_BYTES {
                    emit(sender, "notice", "Skipped a message over the 64 KiB limit.").await;
                } else {
                    emit(sender, "message", Message::from_sample(&sample)).await;
                }
            }
            _ = poll.tick() => {
                let next = match (zenoh::is_linked(&session).await, status) {
                    (true, _) => "connected",
                    (false, "connecting") => "connecting",
                    (false, _) => "reconnecting",
                };
                if next != status || reported_at.elapsed() > Duration::from_secs(5) {
                    status = next;
                    reported_at = Instant::now();
                    emit(sender, "status", status).await;
                }
                if traffic.dropped() > dropped {
                    dropped = traffic.dropped();
                    emit(sender, "notice", format!("Dropped {dropped} messages because the viewer fell behind.")).await;
                }
            }
        }
    }
}
