use std::{
    net::TcpListener,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{ensure, Result};
use tokio::time::{sleep, timeout};
use vs_data_store::{
    database::view::DataView, datapoints::Datapoint, primitives::Primitives, topics::TopicKey,
};
use vs_logging::init_logging_test;
use vs_wtf::{Timepoint, Timespan};

use crate::{
    broker::{time::BrokerTime, Broker},
    commander::linear::LinearBrokerCommander,
    node::{info::BrokerNodeInfo, BrokerNode},
    task::{
        config::BrokerTaskConfig, state::BrokerTaskStatus, subscription::BrokerTaskSubscription,
        BrokerTask,
    },
};

use super::{ZenohBrokerAdapter, ZenohBrokerConfig, ZenohBrokerRole};

struct EchoTask {
    input: TopicKey,
    output: TopicKey,
}

impl BrokerTask for EchoTask {
    fn get_config(&self) -> BrokerTaskConfig {
        BrokerTaskConfig::new_with_id(1, "Echo")
            .with_subscription(BrokerTaskSubscription::new_latest(&self.input))
    }

    fn on_execute(&mut self, inputs: &DataView, time: &BrokerTime) -> Result<DataView> {
        let value = inputs.get_latest::<_, u64>(&self.input)?;
        let mut outputs = DataView::new_timed(time.time_monotonic.clone());
        outputs.add_latest(&self.output, value + 1)?;
        Ok(outputs)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn broker_sends_inputs_and_stores_zenoh_task_output() -> Result<()> {
    init_logging_test()?;
    let address = TcpListener::bind("127.0.0.1:0")?.local_addr()?;
    let endpoint = format!("tcp/{address}");
    let node_id = 1;
    let prefix = "vs-broker/test/zenoh";
    let mut broker_config = ZenohBrokerConfig::new(ZenohBrokerRole::Broker { node_id }, prefix);
    broker_config.listen_endpoints.push(endpoint.clone());
    broker_config.queue_capacity = 4;
    let mut node_config = ZenohBrokerConfig::new(ZenohBrokerRole::Node { node_id }, prefix);
    node_config.connect_endpoints.push(endpoint);
    node_config.match_poll_interval = Duration::from_millis(1);

    let mut broker = Broker::new(LinearBrokerCommander::new());
    let broker_adapter = Arc::new(tokio::sync::Mutex::new(
        ZenohBrokerAdapter::new(broker_config).await?,
    ));
    broker.add_adapter(broker_adapter);

    let mut node = BrokerNode::new(
        BrokerNodeInfo::new_with_id(node_id, "echo node"),
        Arc::new(tokio::sync::Mutex::new(
            ZenohBrokerAdapter::new(node_config).await?,
        )),
    );
    let input = TopicKey::from_str("test/echo/in");
    let output = TopicKey::from_str("test/echo/out");
    node.add_task(Arc::new(Mutex::new(EchoTask {
        input: input.clone(),
        output: output.clone(),
    })))?;
    broker
        .datastore
        .lock()
        .unwrap()
        .add_datapoints(vec![Datapoint::new(
            &input,
            Timepoint::zero(),
            Primitives::Integer(41),
        )]);

    timeout(Duration::from_secs(5), async {
        loop {
            {
                let broker_tick = broker.tick(Timespan::new_ms(5.0));
                tokio::pin!(broker_tick);
                loop {
                    tokio::select! {
                        result = &mut broker_tick => { result?; break; }
                        _ = sleep(Duration::from_millis(1)) => node.tick()?,
                    }
                }
            }
            if let Some(state) = broker.task_states.get(&1) {
                ensure!(state.status == BrokerTaskStatus::Completed);
                let store = broker.datastore.lock().unwrap();
                let points = store.get_latest_datapoints(&output)?;
                ensure!(points.len() == 1 && points[0].value == Primitives::Integer(42));
                return Ok::<_, anyhow::Error>(());
            }
            sleep(Duration::from_millis(1)).await;
        }
    })
    .await??;
    Ok(())
}
