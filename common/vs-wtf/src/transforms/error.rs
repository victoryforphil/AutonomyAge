use std::error::Error;
use std::fmt;

use super::Stamp;

/// Why a sample was not stored.
#[derive(Clone, Debug, PartialEq)]
pub enum InsertError {
    EmptyFrame,
    InvalidTransform {
        child: String,
        reason: &'static str,
    },
    /// `parent` is `child` itself or already descends from it.
    Cycle {
        parent: String,
        child: String,
    },
    /// The child was published as both static and dynamic.
    KindChanged {
        child: String,
    },
    /// Older than the history kept for this transform.
    Outdated {
        child: String,
        stamp: Stamp,
        newest: Stamp,
    },
}

impl fmt::Display for InsertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFrame => write!(f, "transform has an empty frame id"),
            Self::InvalidTransform { child, reason } => {
                write!(f, "transform of '{child}' {reason}")
            }
            Self::Cycle { parent, child } => write!(
                f,
                "making '{parent}' the parent of '{child}' would create a cycle"
            ),
            Self::KindChanged { child } => {
                write!(f, "'{child}' is published as both static and dynamic")
            }
            Self::Outdated {
                child,
                stamp,
                newest,
            } => write!(
                f,
                "transform of '{child}' at {stamp} is too old to keep (newest is {newest})"
            ),
        }
    }
}

impl Error for InsertError {}

/// Why a lookup has no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LookupError {
    UnknownFrame {
        frame: String,
    },
    /// The two frames are in separate trees, named by their roots.
    Disconnected {
        target: String,
        target_root: String,
        source: String,
        source_root: String,
    },
    /// For `Latest`: one edge's data ends before another's begins. `parent` to
    /// `child` is the one that ends first, usually because it stopped updating.
    NoCommonTime {
        parent: String,
        child: String,
        newest: Stamp,
        other_parent: String,
        other_child: String,
        other_oldest: Stamp,
    },
    /// `requested` is before the oldest sample of the `parent` to `child` edge.
    ExtrapolationPast {
        parent: String,
        child: String,
        requested: Stamp,
        oldest: Stamp,
        newest: Stamp,
    },
    /// `requested` is after the newest sample of the `parent` to `child` edge.
    ExtrapolationFuture {
        parent: String,
        child: String,
        requested: Stamp,
        oldest: Stamp,
        newest: Stamp,
    },
}

impl Error for LookupError {}

impl LookupError {
    /// Whether samples arriving in time order can still satisfy the lookup.
    pub fn may_resolve_later(&self) -> bool {
        !matches!(self, Self::ExtrapolationPast { .. })
    }
}

impl fmt::Display for LookupError {
    // `source` is a frame name here, so this type does not use it as a cause.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownFrame { frame } => write!(f, "unknown frame '{frame}'"),
            Self::Disconnected {
                target,
                target_root,
                source,
                source_root,
            } => write!(
                f,
                "no connection between '{target}' (tree '{target_root}') and \
                 '{source}' (tree '{source_root}')"
            ),
            Self::NoCommonTime {
                parent,
                child,
                newest,
                other_parent,
                other_child,
                other_oldest,
            } => write!(
                f,
                "no common time: '{parent}' to '{child}' has no data after {newest}, \
                 '{other_parent}' to '{other_child}' starts at {other_oldest}"
            ),
            Self::ExtrapolationPast {
                parent,
                child,
                requested,
                oldest,
                newest,
            } => write!(
                f,
                "extrapolation into the past: {requested} requested, \
                 '{parent}' to '{child}' covers {oldest} to {newest}"
            ),
            Self::ExtrapolationFuture {
                parent,
                child,
                requested,
                oldest,
                newest,
            } => write!(
                f,
                "extrapolation into the future: {requested} requested, \
                 '{parent}' to '{child}' covers {oldest} to {newest}"
            ),
        }
    }
}
