use std::time::Duration;

use serde_json::json;
use zenoh::Config;

use crate::node::NodeID;

/// Broker-side and node-side roles over a Zenoh peer session.
#[derive(Debug, Clone, Copy)]
pub enum ZenohBrokerRole {
    Broker { node_id: NodeID },
    Node { node_id: NodeID },
}

/// Configuration for one broker-node pair.
///
/// Both peers must use the same key prefix and node ID.
#[derive(Debug, Clone)]
pub struct ZenohBrokerConfig {
    pub role: ZenohBrokerRole,
    /// A concrete Zenoh key prefix for this broker's traffic.
    pub key_prefix: String,
    /// Explicit local listeners. Leave both lists empty for multicast discovery.
    pub listen_endpoints: Vec<String>,
    /// Explicit remote endpoints to connect to.
    pub connect_endpoints: Vec<String>,
    /// Maximum number of messages in each local transport queue.
    pub queue_capacity: usize,
    /// How long an outbound message may wait for a matching subscriber.
    pub match_timeout: Duration,
    /// Delay between subscriber match checks.
    pub match_poll_interval: Duration,
}

impl ZenohBrokerConfig {
    pub fn new(role: ZenohBrokerRole, key_prefix: impl Into<String>) -> Self {
        Self {
            role,
            key_prefix: key_prefix.into(),
            listen_endpoints: Vec::new(),
            connect_endpoints: Vec::new(),
            queue_capacity: 128,
            match_timeout: Duration::from_secs(5),
            match_poll_interval: Duration::from_millis(10),
        }
    }

    pub(super) fn session_config(&self) -> zenoh::Result<Config> {
        let mut config = json!({ "mode": "peer" });
        if !self.listen_endpoints.is_empty() || !self.connect_endpoints.is_empty() {
            config["scouting"] = json!({ "multicast": { "enabled": false } });
            config["listen"] = json!({ "endpoints": self.listen_endpoints });
            config["connect"] = json!({ "endpoints": self.connect_endpoints });
        }
        Config::from_json5(&config.to_string())
    }

    pub(super) fn keys(&self) -> (String, String) {
        let (node_id, inbound, outbound) = match self.role {
            ZenohBrokerRole::Broker { node_id } => (node_id, "outbox", "inbox"),
            ZenohBrokerRole::Node { node_id } => (node_id, "inbox", "outbox"),
        };
        let root = format!("{}/nodes/{node_id}", self.key_prefix);
        (format!("{root}/{inbound}"), format!("{root}/{outbound}"))
    }
}
