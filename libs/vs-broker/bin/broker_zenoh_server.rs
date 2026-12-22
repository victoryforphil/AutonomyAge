use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use clap::Parser;
use tokio::time::sleep;
use tracing::info;
use vs_broker::{
    adapters::{
        channel::ChannelBrokerAdapter,
        zenoh::{ZenohBrokerAdapter, ZenohBrokerConfig, ZenohBrokerRole},
    },
    broker::{time::BrokerTime, Broker},
    commander::linear::LinearBrokerCommander,
    node::{info::BrokerNodeInfo, BrokerNode, NodeID},
    task::{
        config::{BrokerCommanderFlags, BrokerTaskConfig},
        subscription::BrokerTaskSubscription,
        BrokerTask,
    },
};
use vs_data_store::{database::view::DataView, primitives::Primitives, topics::TopicKey};
use vs_logging::{init_logging, LogArgs};
use vs_wtf::Timespan;

#[derive(Parser)]
#[command(about = "Run a Zenoh broker with a local listener task")]
struct Args {
    /// Node ID shared by the broker and node.
    #[arg(long, default_value_t = 1)]
    node_id: NodeID,

    /// Zenoh key prefix shared by the broker and node.
    #[arg(long, default_value = "vs-broker/v1/dev")]
    key_prefix: String,

    /// TCP endpoint to listen on. Omit for multicast discovery.
    #[arg(long)]
    endpoint: Option<String>,

    /// Seconds to wait for a matching node subscription.
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..))]
    match_timeout_secs: u64,
}

struct Listener {
    topic: TopicKey,
    last_value: Option<i64>,
}

impl BrokerTask for Listener {
    fn get_config(&self) -> BrokerTaskConfig {
        BrokerTaskConfig::new("Listener")
            .with_subscription(BrokerTaskSubscription::new_latest(&self.topic))
            .with_flag(BrokerCommanderFlags::NonBlocking)
    }

    fn on_execute(&mut self, inputs: &DataView, _time: &BrokerTime) -> Result<DataView> {
        if let Some(Primitives::Integer(value)) =
            inputs.maps.get(&self.topic).map(|point| &point.value)
        {
            if self.last_value != Some(*value) {
                info!(topic = %self.topic, value, "Listener received tick");
                self.last_value = Some(*value);
            }
        }
        Ok(DataView::new())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let _logging = init_logging(LogArgs::new("broker-zenoh-server"))?;
    let node_id = args.node_id;
    let mut config = ZenohBrokerConfig::new(ZenohBrokerRole::Broker { node_id }, args.key_prefix);
    config.listen_endpoints.extend(args.endpoint);
    config.match_timeout = Duration::from_secs(args.match_timeout_secs);
    info!(node_id, key_prefix = %config.key_prefix, "Opening Zenoh broker");
    let adapter = ZenohBrokerAdapter::new(config).await?;
    let mut broker = Broker::new(LinearBrokerCommander::new());
    broker.add_adapter(Arc::new(tokio::sync::Mutex::new(adapter)));

    let (broker_channel, listener_channel) = ChannelBrokerAdapter::new_pair();
    broker.add_adapter(broker_channel);
    let mut listener = BrokerNode::new(BrokerNodeInfo::new("Zenoh listener"), listener_channel);
    listener.add_task(Arc::new(Mutex::new(Listener {
        topic: TopicKey::from_str("test/topic/a"),
        last_value: None,
    })))?;
    listener.init()?;
    info!(node_id, "Zenoh listener ready");

    let run_listener = async {
        loop {
            listener.tick()?;
            sleep(Duration::from_millis(5)).await;
        }
    };
    let run_broker = async {
        loop {
            broker.tick(Timespan::new_ms(5.0)).await?;
            sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::select! {
        result = run_listener => result,
        result = run_broker => result,
    }
}
