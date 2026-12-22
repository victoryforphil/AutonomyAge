use std::time::Duration;

use anyhow::{bail, Error, Result};
use tokio::time::timeout;
use vs_broker::adapters::tcp::message::TcpBrokerMessage;
use vs_data_store::primitives::Primitives;
use vs_logging::init_logging_test;
use zenoh::Config;

use super::{receive_once, send_tick};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn task_ticker_output_round_trips_through_zenoh() -> Result<()> {
    init_logging_test()?;
    let config = Config::from_json5(
        r#"{
            mode: "peer",
            listen: { endpoints: [] },
            scouting: { multicast: { enabled: false } }
        }"#,
    )
    .map_err(Error::from_boxed)?;
    let session = zenoh::open(config).await.map_err(Error::from_boxed)?;
    let key = "vs-broker/test/from/node-a";
    let topic = "test/topic/lab";
    let (_, message) = timeout(Duration::from_secs(5), async {
        tokio::try_join!(send_tick(&session, key, topic), receive_once(&session, key))
    })
    .await??;

    let TcpBrokerMessage::Outputs(outputs) = message else {
        bail!("expected broker outputs");
    };
    let [point] = outputs.as_slice() else {
        bail!("expected one datapoint, received {}", outputs.len());
    };
    assert_eq!(point.topic.display_name(), topic);
    assert_eq!(point.value, Primitives::Integer(1));
    Ok(())
}
