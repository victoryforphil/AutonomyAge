use std::time::Duration;

use anyhow::{bail, Error, Result};
use tokio::time::timeout;
use vs_broker::adapters::tcp::message::TcpBrokerMessage;
use vs_data_store::primitives::Primitives;
use vs_logging::init_logging_test;
use zenoh::Config;

use super::args::{cli, settings};
use super::{receive_once, send_tick};

#[test]
fn startup_settings_and_subcommand_options_work_together() {
    let cli = cli().unwrap();
    let matches = cli
        .clone()
        .try_get_matches_from([
            "lab-zenoh-poc",
            "send",
            "--key",
            "my/key",
            "--topic",
            "my/topic",
        ])
        .unwrap();
    let args = settings(&cli, &matches)
        .env([
            ("LAB_ZENOH_POC_KEY", "ignored"),
            ("LAB_ZENOH_POC_TIMEOUT_SECS", "7"),
        ])
        .try_parse()
        .unwrap();
    assert_eq!(args.key, "my/key");
    assert_eq!(args.timeout_secs, 7);
    let send = matches.subcommand_matches("send").unwrap();
    assert_eq!(
        send.get_one::<String>("topic").map(String::as_str),
        Some("my/topic")
    );
}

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
