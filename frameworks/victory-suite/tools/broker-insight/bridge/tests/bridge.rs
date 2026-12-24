// Adapted from zmq-insight's bridge/tests/bridge.rs.

use std::{
    net::TcpListener,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::{to_bytes, Body},
    http::{Method, Request, StatusCode},
};
use broker_insight::Defaults;
use clap::Parser;
use serde_json::{json, Value};
use tokio::time::{sleep, timeout};
use tokio_stream::StreamExt;
use tower::ServiceExt;
use vs_broker::{
    adapters::zenoh::{
        Execution, ZenohBrokerAdapter, ZenohBrokerConfig, ZenohBrokerMessage, ZenohBrokerRole,
    },
    broker::time::BrokerTime,
    node::{info::BrokerNodeInfo, BrokerNode},
    task::{config::BrokerTaskConfig, example::task_ticker::TaskTicker},
};
use vs_data_store::topics::TopicKey;

fn router(workspace_path: Option<PathBuf>) -> axum::Router {
    broker_insight::router(workspace_path, Defaults::parse_from(["test"]))
}

fn request(method: Method, path: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header("host", "127.0.0.1:3030")
        .header("origin", "http://127.0.0.1:3030")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = to_bytes(response.into_body(), 512 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// Reads `message` events until one has the expected payload type.
async fn next_message(events: &mut axum::body::BodyDataStream, kind: &str) -> Value {
    let mut buffer = String::new();
    timeout(Duration::from_secs(10), async {
        loop {
            while let Some(end) = buffer.find("\n\n") {
                let event: String = buffer.drain(..end + 2).collect();
                if let Some(data) = event.trim_end().strip_prefix("event: message\ndata: ") {
                    let message: Value = serde_json::from_str(data).unwrap();
                    if message["frames"][1]["decoded"][0]["kind"] == kind {
                        return message;
                    }
                }
            }
            let chunk = events.next().await.unwrap().unwrap();
            buffer.push_str(std::str::from_utf8(&chunk).unwrap());
        }
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn captures_a_zenoh_node_and_runs_its_task() {
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let endpoint = format!("tcp/{address}");
    let prefix = "broker-insight/test";
    let app = router(None);

    let response = app
        .clone()
        .oneshot(request(
            Method::GET,
            &format!("/api/subscribe?endpoint={endpoint}&key={prefix}/nodes/*/*"),
            Value::Null,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let mut events = response.into_body().into_data_stream();

    let mut config = ZenohBrokerConfig::new(ZenohBrokerRole::Node { node_id: 7 }, prefix);
    config.listen_endpoints.push(endpoint.clone());
    config.match_timeout = Duration::from_secs(10);
    let mut node = BrokerNode::new(
        BrokerNodeInfo::new_with_id(7, "test node"),
        Arc::new(tokio::sync::Mutex::new(
            ZenohBrokerAdapter::new(config).await.unwrap(),
        )),
    );
    let ticker = TaskTicker::new(TopicKey::from_str("test/insight"));
    node.add_task(Arc::new(Mutex::new(ticker))).unwrap();
    node.init().unwrap();
    let node = tokio::spawn(async move {
        loop {
            node.tick().unwrap();
            sleep(Duration::from_millis(5)).await;
        }
    });

    let registration = next_message(&mut events, "NewTask").await;
    assert_eq!(
        registration["frames"][0]["text"],
        format!("{prefix}/nodes/7/outbox")
    );
    let registered = registration["frames"][1]["decoded"][0]["json"]
        .as_str()
        .unwrap();
    let registered: Value = serde_json::from_str(registered).unwrap();

    let task: BrokerTaskConfig = serde_json::from_value(registered["NewTask"].clone()).unwrap();
    let execute = serde_json::to_string(&ZenohBrokerMessage::ExecuteTask(Execution {
        id: 1,
        task: task.clone(),
        time: BrokerTime::default(),
        inputs: Vec::new(),
    }))
    .unwrap();
    let body = json!({
        "endpoint": endpoint,
        "key": format!("{prefix}/nodes/7/inbox"),
        "payload": execute,
    });
    let response = app
        .clone()
        .oneshot(request(Method::POST, "/api/request", body))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let reply = json_body(response).await;
    let view = &reply["reply"]["frames"][1]["decoded"][0];
    assert_eq!(view["kind"], "TaskResponse");
    let completion: Value = serde_json::from_str(view["json"].as_str().unwrap()).unwrap();
    let completion = &completion["TaskResponse"];
    assert_eq!(completion["task_id"], task.task_id);
    // The bridge replaces the pasted ID with one the broker never issues.
    let id = completion["id"].as_u64().unwrap();
    assert!(id >= 1 << 63);

    // The traffic subscription sees both halves of the exchange.
    for kind in ["ExecuteTask", "TaskResponse"] {
        let message = next_message(&mut events, kind).await;
        let json = message["frames"][1]["decoded"][0]["json"].as_str().unwrap();
        assert!(json.contains(&id.to_string()));
    }

    for (key, payload) in [
        ("nodes/7/outbox", execute.clone()),
        ("nodes/*/inbox", execute.clone()),
        ("nodes/7/inbox", registered.to_string()),
        ("nodes/7/inbox", "{}".to_owned()),
    ] {
        let body =
            json!({"endpoint": endpoint, "key": format!("{prefix}/{key}"), "payload": payload});
        let response = app
            .clone()
            .oneshot(request(Method::POST, "/api/request", body))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    assert!(!node.is_finished());
    node.abort();
}

#[tokio::test]
async fn desktop_saves_empty_workspaces_and_rejects_cross_origin_writes() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("desktop").join("connections.json");
    let app = router(Some(path.clone()));
    let initial = app
        .clone()
        .oneshot(request(Method::GET, "/api/workspace", Value::Null))
        .await
        .unwrap();
    assert_eq!(
        json_body(initial).await["connections"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let mut foreign = request(Method::PUT, "/api/workspace", json!([]));
    foreign
        .headers_mut()
        .insert("origin", "http://127.0.0.1:4000".parse().unwrap());
    let blocked = app.clone().oneshot(foreign).await.unwrap();
    assert_eq!(blocked.status(), StatusCode::FORBIDDEN);
    assert!(!path.exists());

    let saved = app
        .oneshot(request(Method::PUT, "/api/workspace", json!([])))
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);
    let reopened = router(Some(path))
        .oneshot(request(Method::GET, "/api/workspace", Value::Null))
        .await
        .unwrap();
    assert_eq!(
        json_body(reopened).await,
        json!({"mode": "desktop", "connections": []})
    );
}

#[tokio::test]
async fn desktop_persists_wide_and_compact_layouts_independently() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("connections.json");
    let app = router(Some(path.clone()));
    let layout = json!({"grid": {}, "panels": {"traffic": {}}});
    let saved = app
        .clone()
        .oneshot(request(Method::PUT, "/api/layout/wide", layout.clone()))
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);

    let reopened = router(Some(path));
    let wide = reopened
        .clone()
        .oneshot(request(Method::GET, "/api/layout/wide", Value::Null))
        .await
        .unwrap();
    assert_eq!(json_body(wide).await, layout);
    let compact = reopened
        .oneshot(request(Method::GET, "/api/layout/compact", Value::Null))
        .await
        .unwrap();
    assert_eq!(json_body(compact).await, Value::Null);
}
