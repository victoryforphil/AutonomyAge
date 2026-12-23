//! Let `conf` read a streaming parser without losing its first error.
//!
//! `conf` keeps walking a map after a value fails so that it can report several
//! errors, and leaves duplicate and unknown values unread. Both leave a streaming
//! parser mid-value, where the next read replaces the real error with a syntax one.

use std::cell::RefCell;

use conf::{ConfBuilder, ConfSerde};
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use super::ConfigError;
use crate::text::{Consumer, Stopped};

/// Layer a document under the arguments and environment held by a `conf` builder.
pub(super) struct Overlay<A: ConfSerde>(pub(super) ConfBuilder<A>);

impl<A: ConfSerde> Consumer for Overlay<A> {
    type Output = A;
    type Error = ConfigError;

    fn consume<'de, D: Deserializer<'de>>(
        self,
        name: &str,
        deserializer: D,
    ) -> Result<A, Stopped<ConfigError>> {
        let failure = Failure::default();
        let guarded = Guard {
            inner: deserializer,
            failure: &failure,
        };
        let parsed = self.0.doc(name, guarded).try_parse();
        match failure.0.into_inner() {
            Some(message) => Err(Stopped::Document(message)),
            None => parsed.map_err(|error| Stopped::Consumer(error.into())),
        }
    }
}

/// The first parser or schema error in the document.
#[derive(Default)]
struct Failure(RefCell<Option<String>>);

impl Failure {
    fn record<T, E: serde::de::Error>(&self, result: Result<T, E>) -> Result<T, E> {
        result.inspect_err(|error| {
            self.0.borrow_mut().get_or_insert_with(|| error.to_string());
        })
    }

    /// Stop reading once the parser's position can no longer be trusted.
    fn check<E: serde::de::Error>(&self) -> Result<(), E> {
        match &*self.0.borrow() {
            Some(message) => Err(E::custom(message)),
            None => Ok(()),
        }
    }
}

/// Wraps the seeds, deserializers, and visitors on the path that `conf` walks.
struct Guard<'a, T> {
    inner: T,
    failure: &'a Failure,
}

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Guard<'_, S> {
    type Value = S::Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<S::Value, D::Error> {
        self.inner.deserialize(Guard {
            inner: deserializer,
            failure: self.failure,
        })
    }
}

macro_rules! forward {
    ($($method:ident($($arg:ident: $ty:ty),*))*) => {$(
        fn $method<V: Visitor<'de>>(self, $($arg: $ty,)* visitor: V) -> Result<V::Value, D::Error> {
            self.inner.$method($($arg,)* visitor)
        }
    )*};
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Guard<'_, D> {
    type Error = D::Error;

    // `conf` requests its structs with these two methods, and discards the error.
    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        let failure = self.failure;
        failure.record(self.inner.deserialize_map(Guard {
            inner: visitor,
            failure,
        }))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        let failure = self.failure;
        let visitor = Guard {
            inner: visitor,
            failure,
        };
        failure.record(self.inner.deserialize_struct(name, fields, visitor))
    }

    // Anything else is a field value, whose errors reach `next_value_seed`.
    forward! {
        deserialize_any() deserialize_bool()
        deserialize_i8() deserialize_i16() deserialize_i32() deserialize_i64() deserialize_i128()
        deserialize_u8() deserialize_u16() deserialize_u32() deserialize_u64() deserialize_u128()
        deserialize_f32() deserialize_f64() deserialize_char()
        deserialize_str() deserialize_string() deserialize_bytes() deserialize_byte_buf()
        deserialize_option() deserialize_unit() deserialize_seq()
        deserialize_identifier() deserialize_ignored_any()
        deserialize_unit_struct(name: &'static str)
        deserialize_newtype_struct(name: &'static str)
        deserialize_tuple(len: usize)
        deserialize_tuple_struct(name: &'static str, len: usize)
        deserialize_enum(name: &'static str, variants: &'static [&'static str])
    }

    fn is_human_readable(&self) -> bool {
        self.inner.is_human_readable()
    }
}

// JSON and YAML answer a map or struct request with a map, or a sequence of fields.
impl<'de, V: Visitor<'de>> Visitor<'de> for Guard<'_, V> {
    type Value = V::Value;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.inner.expecting(formatter)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, access: A) -> Result<V::Value, A::Error> {
        self.inner.visit_seq(access)
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<V::Value, A::Error> {
        self.inner.visit_map(GuardedMap {
            access,
            failure: self.failure,
            unread_value: false,
        })
    }
}

struct GuardedMap<'a, A> {
    access: A,
    failure: &'a Failure,
    unread_value: bool,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for GuardedMap<'_, A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        self.failure.check()?;
        if self.unread_value {
            self.failure
                .record(self.access.next_value::<IgnoredAny>())?;
        }
        let key = self.failure.record(self.access.next_key_seed(seed))?;
        self.unread_value = key.is_some();
        Ok(key)
    }

    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, A::Error> {
        self.unread_value = false;
        self.failure.record(self.access.next_value_seed(Guard {
            inner: seed,
            failure: self.failure,
        }))
    }

    fn size_hint(&self) -> Option<usize> {
        self.access.size_hint()
    }
}
