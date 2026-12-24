use serde::{Deserialize, Serialize};
use vs_data_store::datapoints::Datapoint;

use crate::{
    broker::time::BrokerTime,
    task::{config::BrokerTaskConfig, BrokerTaskID},
};

/// MessagePack payload exchanged by the Zenoh broker adapter.
#[derive(Debug, Deserialize, Serialize)]
pub enum ZenohBrokerMessage {
    NewTask(BrokerTaskConfig),
    ExecuteTask(Execution),
    TaskResponse(Completion),
}

/// A request to run a task with its broker clock and inputs.
#[derive(Debug, Deserialize, Serialize)]
pub struct Execution {
    pub id: u64,
    pub task: BrokerTaskConfig,
    pub time: BrokerTime,
    pub inputs: Vec<Datapoint>,
}

/// The response to an execution, with that execution's ID and outputs.
#[derive(Debug, Deserialize, Serialize)]
pub struct Completion {
    pub id: u64,
    pub task_id: BrokerTaskID,
    pub outputs: Vec<Datapoint>,
}
