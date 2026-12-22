//! Run Serde consumers against native text parsers and merged documents.

#[cfg(any(feature = "lua", feature = "yaml", feature = "json"))]
use std::marker::PhantomData;
#[cfg(any(feature = "yaml", feature = "json"))]
use std::path::Path;

#[cfg(any(feature = "lua", feature = "yaml", feature = "json"))]
use serde::de::DeserializeOwned;
use serde::{
    de::{value, Error as _},
    Deserializer,
};
use serde_path_to_error::Track;

#[cfg(any(feature = "yaml", feature = "json"))]
use crate::load;
use crate::Error;

/// Why a [`Consumer`] stopped before the end of the document.
pub(crate) enum Stopped<E> {
    /// The parser or schema rejected the document with this message.
    Document(String),
    /// The consumer failed for a reason of its own.
    #[cfg_attr(not(feature = "config"), allow(dead_code))]
    Consumer(E),
}

/// An operation on a deserializer that borrows its parser's state. YAML only
/// lends its deserializer to a callback, so it cannot be returned to the caller.
pub(crate) trait Consumer {
    type Output;
    type Error: From<Error>;

    fn consume<'de, D: Deserializer<'de>>(
        self,
        name: &str,
        deserializer: D,
    ) -> Result<Self::Output, Stopped<Self::Error>>;
}

/// Deserialize an owned value with its Serde implementation.
#[cfg(any(feature = "lua", feature = "yaml", feature = "json"))]
pub(crate) struct Typed<T>(PhantomData<fn() -> T>);

#[cfg(any(feature = "lua", feature = "yaml", feature = "json"))]
impl<T> Default for Typed<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

#[cfg(any(feature = "lua", feature = "yaml", feature = "json"))]
impl<T: DeserializeOwned> Consumer for Typed<T> {
    type Output = T;
    type Error = Error;

    fn consume<'de, D: Deserializer<'de>>(
        self,
        _: &str,
        deserializer: D,
    ) -> Result<T, Stopped<Error>> {
        T::deserialize(deserializer).map_err(|error| Stopped::Document(error.to_string()))
    }
}

/// Preserve the field path when a consumer rejects a document.
pub(crate) fn consume<'de, C: Consumer>(
    consumer: C,
    input: &str,
    parser: impl Deserializer<'de>,
) -> Result<C::Output, C::Error> {
    let mut track = Track::new();
    let deserializer = serde_path_to_error::Deserializer::new(parser, &mut track);
    consumer
        .consume(input, deserializer)
        .map_err(|stopped| stopped.into_error(input, track))
}

/// Read a file holding exactly one JSON value.
#[cfg(feature = "json")]
pub(crate) fn json<C: Consumer>(path: &Path, consumer: C) -> Result<C::Output, C::Error> {
    let text = load::read_text(path)?;
    let input = &path.to_string_lossy();
    let mut parser = serde_json::Deserializer::from_str(&text);
    let output = consume(consumer, input, &mut parser)?;
    parser
        .end()
        .map_err(|error| invalid(input, Track::new(), error))?;
    Ok(output)
}

/// Read a file holding exactly one YAML document.
#[cfg(feature = "yaml")]
pub(crate) fn yaml<C: Consumer>(path: &Path, consumer: C) -> Result<C::Output, C::Error> {
    let text = load::read_text(path)?;
    yaml_document(&text, &path.to_string_lossy(), consumer)
}

/// Treat a blank or comment-only YAML file as an empty settings layer.
#[cfg(feature = "yaml")]
pub(crate) fn yaml_layer(path: &Path) -> crate::Result<serde_value::Value> {
    let text = load::read_text(path)?;
    let content = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if content.split(['\r', '\n']).all(|line| {
        let line = line.trim_start_matches([' ', '\t']);
        line.is_empty() || line.starts_with('#')
    }) {
        return Ok(serde_value::Value::Map(Default::default()));
    }
    yaml_document(&text, &path.to_string_lossy(), Typed::default())
}

#[cfg(feature = "yaml")]
fn yaml_document<C: Consumer>(text: &str, input: &str, consumer: C) -> Result<C::Output, C::Error> {
    let mut track = Track::new();
    let mut stopped = None;
    // One-line errors with a position, like the JSON ones.
    let options = serde_saphyr::options! { with_snippet: false };
    let output = serde_saphyr::with_deserializer_from_str_with_options(text, options, |parser| {
        let deserializer = serde_path_to_error::Deserializer::new(parser, &mut track);
        consumer.consume(input, deserializer).map_err(|reason| {
            // Fail the callback so the parser skips its end-of-document checks,
            // and keep the real reason outside its error type.
            stopped = Some(reason);
            serde_saphyr::Error::custom("stopped")
        })
    });
    match stopped {
        Some(stopped) => Err(stopped.into_error(input, track)),
        None => output.map_err(|error| invalid(input, Track::new(), error).into()),
    }
}

impl<E: From<Error>> Stopped<E> {
    fn into_error(self, input: &str, track: Track) -> E {
        match self {
            Self::Document(message) => invalid(input, track, message).into(),
            Self::Consumer(error) => error,
        }
    }
}

fn invalid(input: &str, track: Track, message: impl std::fmt::Display) -> Error {
    Error::Deserialize {
        input: input.to_owned(),
        source: serde_path_to_error::Error::new(track.path(), value::Error::custom(message)),
    }
}
