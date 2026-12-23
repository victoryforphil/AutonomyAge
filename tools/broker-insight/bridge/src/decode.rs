use anyhow::{ensure, Result};
use clap::ValueEnum;
use rmpv::{decode::read_value_ref_with_max_depth, ValueRef};
use serde::{
    de::DeserializeOwned,
    ser::{SerializeMap, SerializeSeq},
    Serialize, Serializer,
};
use serde_json::value::{to_raw_value, RawValue};
use vs_broker::adapters::{tcp::message::TcpBrokerMessage, zenoh::ZenohBrokerMessage};
use vs_data_store::{datapoints::Datapoint, primitives::Primitives};

use crate::capture::Source;

const MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    /// Decode using the selected vs-broker adapter's wire types.
    Broker,
    /// Decode any MessagePack value into JSON.
    Msgpack,
    /// Decode a JSON payload.
    Json,
    /// Show the payload as a hex string.
    Hex,
    /// Emit the original base64 and UTF-8 text, when available.
    Raw,
}

pub fn payload(format: Format, source: Source<'_>, bytes: &[u8]) -> Result<Option<Box<RawValue>>> {
    let value = match format {
        Format::Broker => match source {
            Source::Zenoh { .. } => to_raw_value(&broker_message::<ZenohBrokerMessage>(bytes)?)?,
            Source::Tcp { .. } => to_raw_value(&broker_message::<TcpBrokerMessage>(bytes)?)?,
        },
        Format::Msgpack => to_raw_value(&JsonView(&msgpack_value(bytes)?))?,
        Format::Json => serde_json::from_slice(bytes)?,
        Format::Hex => to_raw_value(
            &bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        )?,
        Format::Raw => return Ok(None),
    };
    Ok(Some(value))
}

/// One structured view of a payload.
#[derive(Serialize)]
pub struct Decoded {
    format: &'static str,
    /// The message type, such as `ExecuteTask`.
    kind: &'static str,
    summary: Option<String>,
    /// JSON text rather than a nested value, because browsers round 64-bit task IDs.
    json: String,
}

/// Returns every structured view that accepts the whole payload, most specific first.
pub fn views(bytes: &[u8]) -> Vec<Decoded> {
    let mut views = Vec::new();
    if let Ok(message) = broker_message::<ZenohBrokerMessage>(bytes) {
        if let Ok(json) = serde_json::to_string(&message) {
            let (kind, summary) = describe(&message);
            views.push(Decoded {
                format: "broker",
                kind,
                summary: Some(summary),
                json,
            });
        }
    }
    if let Ok(value) = msgpack_value(bytes) {
        if let Ok(json) = serde_json::to_string(&JsonView(&value)) {
            views.push(Decoded {
                format: "msgpack",
                kind: "MessagePack",
                summary: None,
                json,
            });
        }
    }
    views
}

fn describe(message: &ZenohBrokerMessage) -> (&'static str, String) {
    match message {
        ZenohBrokerMessage::NewTask(task) => ("NewTask", task.name.clone()),
        ZenohBrokerMessage::ExecuteTask(execution) if execution.inputs.is_empty() => {
            ("ExecuteTask", execution.task.name.clone())
        }
        ZenohBrokerMessage::ExecuteTask(execution) => (
            "ExecuteTask",
            format!("{} · {}", execution.task.name, points(&execution.inputs)),
        ),
        ZenohBrokerMessage::TaskResponse(completion) if completion.outputs.is_empty() => {
            ("TaskResponse", "No outputs".to_owned())
        }
        ZenohBrokerMessage::TaskResponse(completion) => {
            ("TaskResponse", points(&completion.outputs))
        }
    }
}

fn points(points: &[Datapoint]) -> String {
    points
        .iter()
        .map(|point| {
            let topic = point.topic.display_name();
            match &point.value {
                Primitives::Integer(value) => format!("{topic} = {value}"),
                Primitives::Float(value) => format!("{topic} = {value}"),
                Primitives::Boolean(value) => format!("{topic} = {value}"),
                Primitives::Text(value) => format!("{topic} = {value:?}"),
                Primitives::Blob(_) => format!("{topic} = (blob)"),
                value => format!("{topic} = {value:?}"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn read_msgpack<'a>(remaining: &mut &'a [u8]) -> Result<ValueRef<'a>, rmpv::decode::Error> {
    read_value_ref_with_max_depth(remaining, MAX_DEPTH)
}

fn msgpack_value(bytes: &[u8]) -> Result<ValueRef<'_>> {
    let mut remaining = bytes;
    let value = read_msgpack(&mut remaining)?;
    ensure!(
        remaining.is_empty(),
        "trailing bytes after MessagePack value"
    );
    Ok(value)
}

fn broker_message<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    let mut reader = bytes;
    let mut decoder = rmp_serde::Deserializer::new(&mut reader);
    decoder.set_max_depth(MAX_DEPTH);
    let message = T::deserialize(&mut decoder)?;
    ensure!(reader.is_empty(), "trailing bytes after broker message");
    Ok(message)
}

/// Shows a MessagePack value as JSON in wire order. Values that JSON cannot
/// represent, such as extensions and non-finite floats, become strings.
struct JsonView<'a>(&'a ValueRef<'a>);

impl Serialize for JsonView<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            ValueRef::Nil => serializer.serialize_unit(),
            ValueRef::Boolean(value) => serializer.serialize_bool(*value),
            ValueRef::Integer(value) => match (value.as_u64(), value.as_i64()) {
                (Some(value), _) => serializer.serialize_u64(value),
                (None, Some(value)) => serializer.serialize_i64(value),
                (None, None) => serializer.collect_str(value),
            },
            ValueRef::F32(value) if value.is_finite() => serializer.serialize_f32(*value),
            ValueRef::F64(value) if value.is_finite() => serializer.serialize_f64(*value),
            ValueRef::String(value) if value.is_str() => {
                serializer.serialize_str(value.as_str().unwrap_or_default())
            }
            ValueRef::Binary(bytes) => serializer.collect_seq(*bytes),
            ValueRef::Array(values) => {
                let mut array = serializer.serialize_seq(Some(values.len()))?;
                for value in values {
                    array.serialize_element(&JsonView(value))?;
                }
                array.end()
            }
            ValueRef::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    match key {
                        ValueRef::String(key) if key.is_str() => {
                            map.serialize_key(key.as_str().unwrap_or_default())?
                        }
                        key => map.serialize_key(&key.to_string())?,
                    }
                    map.serialize_value(&JsonView(value))?;
                }
                map.end()
            }
            value => serializer.collect_str(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};
    use vs_broker::task::config::BrokerTaskConfig;

    use super::*;

    #[test]
    fn inspects_named_broker_messages_and_rejects_trailing_bytes() -> Result<()> {
        let source = Source::Zenoh {
            key: "vs-broker/v1/dev/nodes/1/outbox",
        };
        let message =
            ZenohBrokerMessage::NewTask(BrokerTaskConfig::new_with_id(u32::MAX, "Talker"));
        let mut bytes = rmp_serde::to_vec_named(&message)?;

        for format in [Format::Broker, Format::Msgpack] {
            let decoded = payload(format, source, &bytes)?.unwrap();
            let decoded: Value = serde_json::from_str(decoded.get())?;
            assert_eq!(decoded.pointer("/NewTask/task_id"), Some(&json!(u32::MAX)));
        }
        let decoded = views(&bytes);
        assert_eq!(
            decoded.iter().map(|view| view.kind).collect::<Vec<_>>(),
            ["NewTask", "MessagePack"]
        );
        assert_eq!(decoded[0].summary.as_deref(), Some("Talker"));

        bytes.push(0xc0);
        assert!(payload(Format::Broker, source, &bytes).is_err());
        assert!(payload(Format::Msgpack, source, &bytes).is_err());
        assert!(payload(Format::Raw, source, &bytes)?.is_none());
        assert!(views(&bytes).is_empty());
        assert!(views(b"{\"json\": true}").is_empty());
        Ok(())
    }

    #[test]
    fn shows_any_messagepack_value_as_json() -> Result<()> {
        // {1: u64::MAX, "z": NaN, "a": bin [1, 2]}
        let mut bytes = vec![0x83, 0x01, 0xcf];
        bytes.extend([0xff; 8]);
        bytes.extend([0xa1, b'z', 0xcb]);
        bytes.extend(f64::NAN.to_be_bytes());
        bytes.extend([0xa1, b'a', 0xc4, 0x02, 1, 2]);

        let decoded = views(&bytes);
        assert_eq!(decoded.len(), 1);
        assert_eq!(
            decoded[0].json,
            r#"{"1":18446744073709551615,"z":"NaN","a":[1,2]}"#
        );
        Ok(())
    }
}
