// Adapted from zmq-insight's bridge/src/workspace.rs.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufReader},
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    extract::{Path as RoutePath, State},
    http::{uri::Authority, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use clap::Parser;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use zenoh::key_expr::keyexpr;

use crate::server::{error, Bridge};

/// Where the starter connections of a new workspace point.
#[derive(Clone, Parser)]
#[command(about = "Inspect live vs-broker traffic")]
pub struct Defaults {
    /// Peer endpoint of the starter connections. Omit for multicast discovery.
    #[arg(long, env = "INSIGHT_ENDPOINT", default_value = "", value_parser = parse_endpoint)]
    endpoint: String,

    /// Broker key prefix of the starter connections.
    #[arg(
        long,
        env = "INSIGHT_KEY_PREFIX",
        default_value = "vs-broker/v1/dev",
        value_parser = parse_key_prefix
    )]
    key_prefix: String,
}

fn parse_endpoint(value: &str) -> Result<String, &'static str> {
    is_endpoint(value)
        .then(|| value.to_owned())
        .ok_or("expected an endpoint such as tcp/127.0.0.1:7447")
}

fn parse_key_prefix(value: &str) -> Result<String, &'static str> {
    keyexpr::new(value)
        .is_ok_and(|key| !key.is_wild())
        .then(|| value.to_owned())
        .ok_or("expected a concrete Zenoh key prefix")
}

/// Accepts `tcp/host:port`, or an empty string for multicast discovery.
pub(crate) fn is_endpoint(endpoint: &str) -> bool {
    if endpoint.is_empty() {
        return true;
    }
    let Some(address) = endpoint.strip_prefix("tcp/") else {
        return false;
    };
    if address.contains('@') {
        return false;
    }
    address.parse::<Authority>().is_ok_and(|authority| {
        let host = authority.host();
        let valid_host = if host.starts_with('[') {
            host.strip_prefix('[')
                .and_then(|host| host.strip_suffix(']'))
                .is_some_and(|host| host.parse::<std::net::Ipv6Addr>().is_ok())
        } else {
            !host.is_empty()
                && host
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte))
        };
        valid_host && authority.port_u16().is_some_and(|port| port > 0)
    })
}

pub(crate) fn is_key_expr(key: &str) -> bool {
    key.len() <= 256 && keyexpr::new(key).is_ok()
}

/// Returns the part of a concrete node inbox key that its outbox shares.
pub(crate) fn node_key(inbox: &str) -> Option<&str> {
    let is_concrete = is_key_expr(inbox) && !inbox.contains('*');
    inbox.strip_suffix("/inbox").filter(|_| is_concrete)
}

#[derive(Clone, Deserialize, Serialize)]
enum SocketType {
    #[serde(rename = "SUB")]
    Sub,
    #[serde(rename = "REQ")]
    Req,
}

/// Saved with each connection so that workspaces stay readable when more
/// transports are added.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Transport {
    Zenoh,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Connection {
    id: String,
    name: String,
    #[serde(rename = "type")]
    socket_type: SocketType,
    transport: Transport,
    endpoint: String,
    key: String,
}

impl Connection {
    fn is_valid(&self) -> bool {
        let valid_key = match self.socket_type {
            SocketType::Sub => is_key_expr(&self.key),
            SocketType::Req => node_key(&self.key).is_some(),
        };
        (1..=64).contains(&self.id.len())
            && !self.name.trim().is_empty()
            && self.name.len() <= 256
            && is_endpoint(&self.endpoint)
            && valid_key
    }
}

#[derive(Clone)]
pub(crate) struct Workspace {
    path: Option<Arc<PathBuf>>,
    defaults: Arc<Vec<Connection>>,
}

impl Workspace {
    pub(crate) fn new(path: Option<PathBuf>, defaults: Defaults) -> Self {
        let Defaults {
            endpoint,
            key_prefix,
        } = defaults;
        let connections = [
            ("broker-traffic", "Broker traffic", SocketType::Sub, "*/*"),
            ("node-1", "Node 1 tasks", SocketType::Req, "1/inbox"),
        ]
        .map(|(id, name, socket_type, node)| Connection {
            id: id.into(),
            name: name.into(),
            socket_type,
            transport: Transport::Zenoh,
            endpoint: endpoint.clone(),
            key: format!("{key_prefix}/nodes/{node}"),
        });
        Self {
            path: path.map(Arc::new),
            defaults: Arc::new(connections.into()),
        }
    }
}

fn load_file<T: DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    match File::open(path) {
        Ok(file) => Ok(Some(serde_json::from_reader(BufReader::new(file))?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn save_file(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let directory = path.parent().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "Missing workspace directory")
    })?;
    fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer_pretty(file.as_file_mut(), value)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

pub(crate) async fn load(State(bridge): State<Bridge>) -> Response {
    let Some(path) = bridge.workspace.path else {
        return Json(json!({"mode": "browser", "connections": &*bridge.workspace.defaults}))
            .into_response();
    };
    match tokio::task::spawn_blocking(move || load_file::<Vec<Connection>>(&path)).await {
        Ok(Ok(saved)) => {
            let connections = saved.as_deref().unwrap_or(&bridge.workspace.defaults);
            Json(json!({"mode": "desktop", "connections": connections})).into_response()
        }
        _ => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not read the desktop workspace.",
        ),
    }
}

fn layout_path(workspace: &Workspace, mode: &str) -> Option<PathBuf> {
    let name = match mode {
        "wide" => "dock-wide-v1.json",
        "compact" => "dock-compact-v1.json",
        _ => return None,
    };
    Some(workspace.path.as_ref()?.with_file_name(name))
}

pub(crate) async fn load_layout(
    State(bridge): State<Bridge>,
    RoutePath(mode): RoutePath<String>,
) -> Response {
    let Some(path) = layout_path(&bridge.workspace, &mode) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::task::spawn_blocking(move || load_file::<Value>(&path)).await {
        Ok(Ok(layout)) => Json(layout).into_response(),
        _ => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not read the dock layout.",
        ),
    }
}

pub(crate) async fn save_layout(
    State(bridge): State<Bridge>,
    RoutePath(mode): RoutePath<String>,
    Json(layout): Json<Value>,
) -> Response {
    let Some(path) = layout_path(&bridge.workspace, &mode) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !layout["grid"].is_object() || !layout["panels"].is_object() {
        return error(StatusCode::BAD_REQUEST, "Invalid dock layout.");
    }
    match tokio::task::spawn_blocking(move || save_file(&path, &layout)).await {
        Ok(Ok(())) => StatusCode::NO_CONTENT.into_response(),
        _ => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save the dock layout.",
        ),
    }
}

pub(crate) async fn save(
    State(bridge): State<Bridge>,
    Json(connections): Json<Vec<Connection>>,
) -> Response {
    let Some(path) = bridge.workspace.path else {
        return error(
            StatusCode::METHOD_NOT_ALLOWED,
            "This workspace is saved in the browser.",
        );
    };
    let mut ids = HashSet::new();
    if connections
        .iter()
        .any(|connection| !connection.is_valid() || !ids.insert(&connection.id))
    {
        return error(
            StatusCode::BAD_REQUEST,
            "The workspace contains an invalid connection.",
        );
    }
    match tokio::task::spawn_blocking(move || save_file(&path, &connections)).await {
        Ok(Ok(())) => StatusCode::NO_CONTENT.into_response(),
        _ => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save the desktop workspace.",
        ),
    }
}
