use std::{
    num::NonZeroU64,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use tokio::time::sleep;
use tracing::info;
use vs_broker::{
    adapters::zenoh::{ZenohBrokerAdapter, ZenohBrokerConfig, ZenohBrokerRole},
    broker::time::BrokerTime,
    node::{info::BrokerNodeInfo, BrokerNode, NodeID},
    task::{
        config::BrokerTaskConfig, example::task_ticker::TaskTicker, trigger::BrokerTaskTrigger,
        BrokerTask,
    },
};
use vs_data_store::{database::view::DataView, topics::TopicKey};
use vs_logging::{init_logging, LogArgs};
use vs_wtf::Timespan;

/// Run a talker task on a remote Zenoh broker node.
#[gdac::config(env_prefix = "BROKER_ZENOH_CLIENT_")]
pub struct BrokerZenohClientArgs {
    /// Node ID shared by the broker and node.
    #[gdac::field(default = 1)]
    node_id: NodeID,

    /// Zenoh key prefix shared by the broker and node.
    #[gdac::field(default = "vs-broker/v1/dev")]
    key_prefix: String,

    /// TCP endpoint to connect to. Omit for multicast discovery.
    endpoint: Option<String>,

    /// Seconds to wait for a matching broker subscription.
    #[gdac::field(default = "30")]
    match_timeout_secs: NonZeroU64,
}

struct Talker(TaskTicker);

impl BrokerTask for Talker {
    fn get_config(&self) -> BrokerTaskConfig {
        self.0
            .get_config()
            .with_trigger(BrokerTaskTrigger::Rate(Timespan::new_secs(1.0)))
    }

    fn on_execute(&mut self, inputs: &DataView, time: &BrokerTime) -> Result<DataView> {
        let outputs = self.0.on_execute(inputs, time)?;
        let topic = &self.0.publish_topic;
        let value: u64 = outputs.get_latest(topic)?;
        info!(%topic, value, "Talker tick");
        Ok(outputs)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: BrokerZenohClientArgs = gdac::parse();
    let _logging = init_logging(LogArgs::new("broker-zenoh-client"))?;
    let node_id = args.node_id;
    let mut config = ZenohBrokerConfig::new(ZenohBrokerRole::Node { node_id }, args.key_prefix);
    config.connect_endpoints.extend(args.endpoint);
    config.match_timeout = Duration::from_secs(args.match_timeout_secs.get());
    info!(node_id, key_prefix = %config.key_prefix, "Opening Zenoh talker");
    let adapter = ZenohBrokerAdapter::new(config).await?;
    let mut node = BrokerNode::new(
        BrokerNodeInfo::new_with_id(node_id, "Zenoh talker"),
        Arc::new(tokio::sync::Mutex::new(adapter)),
    );
    let topic = TopicKey::from_str("test/topic/a");
    node.add_task(Arc::new(Mutex::new(Talker(TaskTicker::new(topic)))))?;
    node.init()?;
    info!(node_id, "Zenoh talker ready");

    loop {
        node.tick()?;
        sleep(Duration::from_millis(5)).await;
    }
}
