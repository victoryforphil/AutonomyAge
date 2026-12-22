use anyhow::{bail, ensure, Context, Result};
use protox::prost_reflect::{
    Cardinality, DescriptorPool, DynamicMessage, FieldDescriptor, Kind, MessageDescriptor, Value,
};

/// Check one message and attach the `vs-config` attributes its schema describes.
pub fn add_message(
    prost: &mut prost_build::Config,
    pool: &DescriptorPool,
    message: &MessageDescriptor,
) -> Result<()> {
    let name = message.full_name();
    for field in message.fields() {
        let options =
            field_options(pool, &field).with_context(|| format!("field {}", field.full_name()))?;
        if !options.is_empty() {
            prost.field_attribute(
                format!(".{}", field.full_name()),
                format!("#[::vs_config::field({})]", options.join(", ")),
            );
        }
    }
    // Prost would also apply this message's attributes to types nested in it.
    ensure!(
        message.child_messages().len() + message.child_enums().len() == 0,
        "message {name}: define nested types at the top level"
    );
    reject_cycles(message, &mut Vec::new())?;

    let option = |key| option(pool, &message.options(), "vs_config.config", key);
    let mut options = Vec::new();
    if let Some(prefix) = option("env_prefix") {
        options.push(format!("env_prefix = {prefix:?}"));
    }
    if let Some(validate) = option("validate") {
        ensure!(
            validate.split("::").all(is_identifier),
            "message {name}: validate must be a Rust function path, found {validate:?}"
        );
        options.push(format!("validate = {validate}"));
    }
    let arguments = match options.is_empty() {
        true => String::new(),
        false => format!("({})", options.join(", ")),
    };
    prost.message_attribute(
        format!(".{name}"),
        format!("#[::vs_config::config{arguments}]"),
    );
    Ok(())
}

/// The `vs_config::field` arguments for one field. Ordinary fields need none.
fn field_options(pool: &DescriptorPool, field: &FieldDescriptor) -> Result<Vec<String>> {
    ensure!(!field.is_map(), "maps are not supported");
    ensure!(
        field.containing_oneof().is_none(),
        "oneofs are not supported"
    );
    let required = field.cardinality() == Cardinality::Required;
    let short = option(pool, &field.options(), "vs_config.field", "short");
    match field.kind() {
        Kind::Message(nested) => {
            ensure!(
                nested.parent_file() == field.parent_file(),
                "message type must be in the same schema"
            );
            ensure!(required, "message fields must be `required`");
            ensure!(short.is_none(), "short needs a scalar field");
            return Ok(vec!["nested".to_owned()]);
        }
        // Prost stores enums as plain integers, so settings would lose the names.
        Kind::Enum(_) => bail!("enums are not supported"),
        Kind::Bytes => bail!("bytes are not supported"),
        _ => {}
    }

    let mut options = Vec::new();
    if let Some(short) = short {
        match short.as_bytes() {
            [flag] if flag.is_ascii_alphanumeric() => {
                options.push(format!("short = {:?}", char::from(*flag)));
            }
            _ => bail!("short must be one ASCII letter or digit, found {short:?}"),
        }
    }
    if field.field_descriptor_proto().default_value.is_some() {
        ensure!(required, "a field with a default must be `required`");
        options.push(format!("default = {}", literal(field.default_value())?));
    }
    Ok(options)
}

/// Write a Protobuf default as a Rust literal.
fn literal(value: Value) -> Result<String> {
    Ok(match value {
        Value::Bool(value) => value.to_string(),
        Value::I32(value) => value.to_string(),
        Value::I64(value) => value.to_string(),
        Value::U32(value) => value.to_string(),
        Value::U64(value) => value.to_string(),
        // The debug form keeps the decimal point that makes a float literal.
        Value::F32(value) if value.is_finite() => format!("{value:?}"),
        Value::F64(value) if value.is_finite() => format!("{value:?}"),
        Value::String(value) => format!("{value:?}"),
        value => bail!("default {value} is not supported"),
    })
}

/// Required groups that contain themselves could never be built.
fn reject_cycles(message: &MessageDescriptor, parents: &mut Vec<String>) -> Result<()> {
    let name = message.full_name().to_owned();
    let repeated = parents.contains(&name);
    parents.push(name);
    ensure!(
        !repeated,
        "config messages form a cycle: {}",
        parents.join(" -> ")
    );
    for field in message.fields() {
        if let Kind::Message(nested) = field.kind() {
            reject_cycles(&nested, parents)?;
        }
    }
    parents.pop();
    Ok(())
}

/// Read an explicitly set string from a custom option. Schemas that do not
/// import the options have none.
fn option(
    pool: &DescriptorPool,
    options: &DynamicMessage,
    extension: &str,
    key: &str,
) -> Option<String> {
    let extension = pool.get_extension_by_name(extension)?;
    let value = options.get_extension(&extension);
    let value = value.as_message()?;
    if !value.has_field_by_name(key) {
        return None;
    }
    Some(value.get_field_by_name(key)?.as_str()?.to_owned())
}

fn is_identifier(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
