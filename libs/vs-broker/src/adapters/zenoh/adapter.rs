use std::{
    collections::{HashMap, HashSet},
    io::ErrorKind,
    mem,
};

use tracing::warn;
use vs_data_store::datapoints::Datapoint;

use crate::{
    adapters::{BrokerAdapter, BrokerAdapterError},
    broker::time::BrokerTime,
    node::NodeID,
    task::{
        config::{BrokerCommanderFlags, BrokerTaskConfig},
        BrokerTaskID,
    },
};

use super::{
    adapter_error,
    config::{ZenohBrokerConfig, ZenohBrokerRole},
    connection::ZenohBrokerConnection,
    message::{Completion, Execution, ZenohBrokerMessage},
};

struct SentExecution {
    first: u64,
    latest: u64,
    last_response: Option<u64>,
    response_pending: bool,
    non_blocking: bool,
}

/// Connects one broker and one node using their configured node ID and key prefix.
pub struct ZenohBrokerAdapter {
    connection: ZenohBrokerConnection,
    node_id: NodeID,
    known_tasks: HashSet<BrokerTaskID>,
    new_tasks: Vec<BrokerTaskConfig>,
    sent_executions: HashMap<BrokerTaskID, SentExecution>,
    staged_inputs: Vec<Datapoint>,
    incoming_execution: Option<Execution>,
    running_execution: Option<(u64, BrokerTaskID)>,
    staged_outputs: Vec<Datapoint>,
    pending_outputs: Vec<Datapoint>,
}

impl ZenohBrokerAdapter {
    pub async fn new(config: ZenohBrokerConfig) -> Result<Self, BrokerAdapterError> {
        let node_id = match config.role {
            ZenohBrokerRole::Broker { node_id } | ZenohBrokerRole::Node { node_id } => node_id,
        };
        Ok(Self {
            connection: ZenohBrokerConnection::open(&config).await?,
            node_id,
            known_tasks: HashSet::new(),
            new_tasks: Vec::new(),
            sent_executions: HashMap::new(),
            staged_inputs: Vec::new(),
            incoming_execution: None,
            running_execution: None,
            staged_outputs: Vec::new(),
            pending_outputs: Vec::new(),
        })
    }

    fn poll_broker(&mut self) -> Result<(), BrokerAdapterError> {
        for _ in 0..self.connection.pending().max(1) {
            match self.connection.recv()? {
                Some(ZenohBrokerMessage::NewTask(mut task)) => {
                    if self.known_tasks.insert(task.task_id) {
                        task.connection_id = self.node_id;
                        self.new_tasks.push(task);
                    }
                }
                Some(ZenohBrokerMessage::TaskResponse(completion)) => {
                    self.record_completion(completion)
                }
                Some(ZenohBrokerMessage::ExecuteTask(_)) => {
                    warn!("Broker peer received a Zenoh execute request")
                }
                None => break,
            }
        }
        Ok(())
    }

    fn record_completion(&mut self, completion: Completion) {
        let Some(sent) = self.sent_executions.get_mut(&completion.task_id) else {
            return;
        };
        if completion.id < sent.first
            || completion.id > sent.latest
            || (!sent.non_blocking && completion.id != sent.latest)
            || sent
                .last_response
                .is_some_and(|previous| completion.id <= previous)
        {
            return;
        }

        self.pending_outputs.extend(completion.outputs);
        sent.last_response = Some(completion.id);
        sent.response_pending = completion.id == sent.latest;
    }

    fn stage_execution(&mut self) -> Result<(), BrokerAdapterError> {
        if self.incoming_execution.is_some() {
            return Ok(());
        }

        match self.connection.recv()? {
            Some(ZenohBrokerMessage::ExecuteTask(execution)) => {
                if !self.known_tasks.contains(&execution.task.task_id) {
                    return Err(adapter_error(
                        ErrorKind::InvalidData,
                        "Zenoh execute request named an unregistered task",
                    ));
                }
                self.incoming_execution = Some(execution);
            }
            Some(_) => warn!("Node peer received an unexpected Zenoh broker message"),
            None => {}
        }
        Ok(())
    }
}

impl BrokerAdapter for ZenohBrokerAdapter {
    fn get_new_tasks(&mut self) -> Result<Vec<BrokerTaskConfig>, BrokerAdapterError> {
        self.poll_broker()?;
        Ok(mem::take(&mut self.new_tasks))
    }

    fn send_new_task(&mut self, task: &BrokerTaskConfig) -> Result<(), BrokerAdapterError> {
        self.connection
            .send(ZenohBrokerMessage::NewTask(task.clone()))?;
        self.known_tasks.insert(task.task_id);
        Ok(())
    }

    fn send_inputs(&mut self, inputs: &Vec<Datapoint>) -> Result<(), BrokerAdapterError> {
        self.staged_inputs.extend_from_slice(inputs);
        Ok(())
    }

    fn recv_inputs(&mut self) -> Result<Vec<Datapoint>, BrokerAdapterError> {
        self.stage_execution()?;
        match self.incoming_execution.as_mut() {
            Some(execution) if !execution.inputs.is_empty() => Ok(mem::take(&mut execution.inputs)),
            _ => Err(BrokerAdapterError::NoPendingInputs),
        }
    }

    fn send_outputs(&mut self, outputs: &Vec<Datapoint>) -> Result<(), BrokerAdapterError> {
        self.staged_outputs.extend_from_slice(outputs);
        Ok(())
    }

    fn recv_outputs(&mut self) -> Result<Vec<Datapoint>, BrokerAdapterError> {
        self.poll_broker()?;
        if self.pending_outputs.is_empty() {
            return Err(BrokerAdapterError::NoPendingOutputs);
        }
        Ok(mem::take(&mut self.pending_outputs))
    }

    fn send_execute(
        &mut self,
        task: &BrokerTaskConfig,
        time: &BrokerTime,
    ) -> Result<(), BrokerAdapterError> {
        // Use contiguous IDs per task so older non-blocking results can be
        // checked against the exact range issued for that task.
        let id = self
            .sent_executions
            .get(&task.task_id)
            .map_or_else(|| rand::random::<u64>() >> 1, |sent| sent.latest + 1);
        let inputs = mem::take(&mut self.staged_inputs);
        self.connection
            .send(ZenohBrokerMessage::ExecuteTask(Execution {
                id,
                task: task.clone(),
                time: time.clone(),
                inputs,
            }))?;

        let sent = self
            .sent_executions
            .entry(task.task_id)
            .or_insert(SentExecution {
                first: id,
                latest: id,
                last_response: None,
                response_pending: false,
                non_blocking: task.flags.contains(&BrokerCommanderFlags::NonBlocking),
            });
        sent.latest = id;
        sent.response_pending = false;
        Ok(())
    }

    fn recv_execute(&mut self) -> Result<Vec<(BrokerTaskConfig, BrokerTime)>, BrokerAdapterError> {
        self.stage_execution()?;
        // Inputs that arrived between recv_inputs and recv_execute belong to the next tick.
        let Some(execution) = self
            .incoming_execution
            .take_if(|execution| execution.inputs.is_empty())
        else {
            return Ok(Vec::new());
        };
        self.running_execution = Some((execution.id, execution.task.task_id));
        self.staged_outputs.clear();
        Ok(vec![(execution.task, execution.time)])
    }

    fn send_response(&mut self, task: &BrokerTaskConfig) -> Result<(), BrokerAdapterError> {
        let Some((id, _)) = self
            .running_execution
            .filter(|(_, task_id)| *task_id == task.task_id)
        else {
            return Err(adapter_error(
                ErrorKind::InvalidInput,
                "no matching Zenoh execution to complete",
            ));
        };
        // Keep the completed invocation intact until the queue accepts it.
        let permit = self.connection.reserve()?;
        self.running_execution = None;
        permit.send(ZenohBrokerMessage::TaskResponse(Completion {
            id,
            task_id: task.task_id,
            outputs: mem::take(&mut self.staged_outputs),
        }));
        Ok(())
    }

    fn recv_response(&mut self, task: &BrokerTaskConfig) -> Result<(), BrokerAdapterError> {
        self.poll_broker()?;
        if self.pending_outputs.is_empty() {
            if let Some(sent) = self.sent_executions.get_mut(&task.task_id) {
                if mem::take(&mut sent.response_pending) {
                    return Ok(());
                }
            }
        }
        Err(BrokerAdapterError::WaitingForTaskResponse)
    }
}
