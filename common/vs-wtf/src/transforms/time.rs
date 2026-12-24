use std::fmt;
use std::num::TryFromIntError;
use std::time::Duration;

use crate::Timepoint;

const NANOS_PER_SEC: i64 = 1_000_000_000;

/// A ROS time stamp in nanoseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Stamp(pub i64);

impl Stamp {
    /// From the fields of `builtin_interfaces/Time`.
    pub fn new(sec: i32, nanosec: u32) -> Self {
        Self(i64::from(sec) * NANOS_PER_SEC + i64::from(nanosec))
    }

    /// Time from `earlier` to `self`, zero if `earlier` is not earlier.
    pub(crate) fn since(self, earlier: Stamp) -> Duration {
        Duration::from_nanos(u64::try_from(self.0.saturating_sub(earlier.0)).unwrap_or(0))
    }
}

impl Stamp {
    pub(crate) fn after(self, duration: Duration) -> Stamp {
        let nanos = i64::try_from(duration.as_nanos()).unwrap_or(i64::MAX);
        Stamp(self.0.saturating_add(nanos))
    }
}

/// Exact nanoseconds since the Unix epoch, without the float arithmetic of
/// [`Timepoint`]. Fails after the year 2262, where `i64` ends.
impl TryFrom<Timepoint> for Stamp {
    type Error = TryFromIntError;

    fn try_from(timepoint: Timepoint) -> Result<Self, Self::Error> {
        i64::try_from(timepoint.ns()).map(Stamp)
    }
}

impl fmt::Display for Stamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let nanos = self.0.unsigned_abs();
        let per_sec = NANOS_PER_SEC.unsigned_abs();
        write!(f, "{sign}{}.{:09}", nanos / per_sec, nanos % per_sec)
    }
}

/// When a lookup is evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookupTime {
    /// The newest time every dynamic transform on the path has data for.
    Latest,
    /// Exactly this stamp. A zero stamp is not treated as `Latest`.
    At(Stamp),
}
