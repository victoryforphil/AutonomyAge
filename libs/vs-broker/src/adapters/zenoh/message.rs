use serde::{Deserialize, Serialize};
use vs_data_store::datapoints::Datapoint;

use crate::{
    broker::time::BrokerTime,
    task::{config::BrokerTaskConfig, BrokerTaskID},
};

#[derive(Debug, Deserialize, Serialize)]
pub(super) enum ZenohBrokerMessage {
    NewTask(BrokerTaskConfig),
    ExecuteTask(Execution),
    TaskResponse(Completion),
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Execution {
    pub id: u64,
    pub task: BrokerTaskConfig,
    pub time: BrokerTime,
    pub inputs: Vec<Datapoint>,
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Completion {
    pub id: u64,
    pub task_id: BrokerTaskID,
    pub outputs: Vec<Datapoint>,
}
