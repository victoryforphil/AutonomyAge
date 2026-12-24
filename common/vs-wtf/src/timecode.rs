use std::ops::{Add, Sub};

use serde::{Deserialize, Serialize};

const NANOS_PER_SEC: u32 = 1_000_000_000;

/// An unsigned count of seconds and nanoseconds.
///
/// Comparison and arithmetic use the exact total in nanoseconds. There are no
/// negative values: subtraction stops at zero, and [`Timecode::checked_sub`]
/// reports it. Addition stops at [`Timecode::MAX`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct Timecode {
    pub(crate) secs: u64,
    pub(crate) nanos: u32,
}

impl PartialEq for Timecode {
    fn eq(&self, other: &Self) -> bool {
        self.ns() == other.ns()
    }
}

impl Eq for Timecode {}

impl PartialOrd for Timecode {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Timecode {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.ns().cmp(&other.ns())
    }
}

impl Timecode {
    /// The largest value.
    pub const MAX: Timecode = Timecode {
        secs: u64::MAX,
        nanos: NANOS_PER_SEC - 1,
    };

    /// Seconds as a float. Precision below one nanosecond is truncated, and at
    /// large values `f64` is coarser than that. Negative values and NaN give
    /// zero. Use [`Timecode::new_ns`] for exact values.
    pub fn new_secs(secs: f64) -> Timecode {
        // Infinity has no fraction, so it needs its own case.
        if secs >= u64::MAX as f64 {
            return Timecode::MAX;
        }
        Timecode::new(secs as u64, (secs.fract() * 1_000_000_000.0) as u32)
    }

    /// Carries whole seconds out of `nanos`, stopping at [`Timecode::MAX`].
    pub fn new(secs: u64, nanos: u32) -> Timecode {
        Timecode::new_ns(u128::from(secs) * u128::from(NANOS_PER_SEC) + u128::from(nanos))
    }

    /// Exact nanoseconds, stopping at [`Timecode::MAX`].
    pub fn new_ns(nanos: u128) -> Timecode {
        let per_sec = u128::from(NANOS_PER_SEC);
        match u64::try_from(nanos / per_sec) {
            Ok(secs) => Timecode {
                secs,
                nanos: (nanos % per_sec) as u32,
            },
            Err(_) => Timecode::MAX,
        }
    }

    /// `self - rhs`, or `None` if `rhs` is larger.
    pub fn checked_sub(self, rhs: Timecode) -> Option<Timecode> {
        self.ns().checked_sub(rhs.ns()).map(Timecode::new_ns)
    }

    pub fn zero() -> Timecode {
        Timecode { secs: 0, nanos: 0 }
    }

    pub fn new_hz(hz: f64) -> Timecode {
        let secs = 1.0 / hz;
        Timecode::new_secs(secs)
    }

    pub fn new_ms(ms: f64) -> Timecode {
        let secs = ms / 1000.0;
        Timecode::new_secs(secs)
    }

    pub fn new_us(us: f64) -> Timecode {
        let secs = us / 1_000_000.0;
        Timecode::new_secs(secs)
    }

    pub fn secs(&self) -> f64 {
        self.secs as f64 + (self.nanos as f64 / 1_000_000_000.0)
    }

    pub fn ms(&self) -> f64 {
        self.secs as f64 * 1000.0 + (self.nanos as f64 / 1_000_000.0)
    }

    pub fn us(&self) -> f64 {
        self.secs as f64 * 1_000_000.0 + (self.nanos as f64 / 1_000.0)
    }
    pub fn hz(&self) -> f64 {
        1.0 / self.secs()
    }

    pub fn ns(&self) -> u128 {
        (self.secs as u128 * 1_000_000_000) + (self.nanos as u128)
    }
}

impl Sub for Timecode {
    type Output = Timecode;

    fn sub(self, rhs: Timecode) -> Timecode {
        Timecode::new_ns(self.ns().saturating_sub(rhs.ns()))
    }
}

impl Add for Timecode {
    type Output = Timecode;

    fn add(self, rhs: Timecode) -> Timecode {
        Timecode::new_ns(self.ns().saturating_add(rhs.ns()))
    }
}

#[cfg(test)]
mod tests_constructors {
    use super::*;

    #[test]
    fn test_timecode_default() {
        let a = Timecode::default();
        assert_eq!(a.secs, 0);
        assert_eq!(a.nanos, 0);
    }

    #[test]
    fn test_timecode_new() {
        let a = Timecode::new_secs(2.0);
        let b = Timecode::new(2, 0);
        let c = Timecode::new_ns(2_000_000_000);
        let d = Timecode::new_us(2_000_000.0);
        let e = Timecode::new_ms(2000.0);
        let f = Timecode::new_hz(0.5);

        assert_eq!(a, b, "1.5s == 1s + 500_000_000ns");
        assert_eq!(a, c, "1.5s == 1_500_000_000ns");
        assert_eq!(a, d, "1.5s == 1_500_000us");
        assert_eq!(a, e, "1.5s == 1500ms");
        assert_eq!(a, f, "1.5s == 1/1.5Hz");
    }

    #[test]
    fn test_timecode_zero() {
        let a = Timecode::zero();
        assert_eq!(a.secs, 0);
        assert_eq!(a.nanos, 0);
    }
}

#[cfg(test)]
mod tests_conversions {
    use super::*;

    #[test]
    fn test_timecode_secs() {
        let a = Timecode::new_secs(1.5);
        assert_eq!(a.secs(), 1.5);
    }

    #[test]
    fn test_timecode_ms() {
        let a = Timecode::new_secs(1.5);
        assert_eq!(a.ms(), 1500.0);
    }

    #[test]
    fn test_timecode_us() {
        let a = Timecode::new_secs(1.5);
        assert_eq!(a.us(), 1_500_000.0);
    }

    #[test]
    fn test_timecode_hz() {
        let a = Timecode::new_secs(1.0);
        assert_eq!(a.hz(), 1.0);
    }

    #[test]
    fn test_timecode_ns() {
        let a = Timecode::new_secs(1.5);
        assert_eq!(a.ns(), 1_500_000_000);
    }
}

#[cfg(test)]
mod tests_math {
    use super::*;

    #[test]
    fn test_timecode_sub() {
        let a = Timecode::new_secs(1.0);
        let b = Timecode::new_secs(0.5);
        let c = a - b;
        assert_eq!(c.secs, 0);
        assert_eq!(c.nanos, 500_000_000);
    }

    #[test]
    fn test_timecode_sub_overflow() {
        let a = Timecode::new_secs(1.0);
        let b = Timecode::new_secs(1.0);
        let c = a - b;
        assert_eq!(c.secs, 0);
        assert_eq!(c.nanos, 0);
    }

    #[test]
    fn test_timecode_add() {
        let a = Timecode::new_secs(1.0);
        let b = Timecode::new_secs(0.5);
        let c = a + b;
        assert_eq!(c.secs, 1);
        assert_eq!(c.nanos, 500_000_000);
    }
}
#[cfg(test)]
mod tests_exact {
    use super::*;

    /// 2026, where one `f64` second step is about 200 ns.
    const NOW: u128 = 1_798_000_000_000_000_000;

    #[test]
    fn keeps_nanoseconds_at_a_current_date() {
        let now = Timecode::new_ns(NOW);
        for gap in [1, 100, 20_000] {
            let later = Timecode::new_ns(NOW + gap);
            assert_eq!((later - now).ns(), gap);
            assert_eq!((now + Timecode::new_ns(gap)).ns(), NOW + gap);
        }
    }

    #[test]
    fn a_negative_difference_is_zero_or_none() {
        let (early, late) = (Timecode::new(1, 0), Timecode::new(3, 500_000_000));
        assert_eq!(early - late, Timecode::zero());
        assert_eq!(early.checked_sub(late), None);
        assert_eq!(late.checked_sub(early), Some(Timecode::new(2, 500_000_000)));
    }

    #[test]
    fn overflow_stops_at_the_largest_value() {
        assert_eq!(Timecode::MAX + Timecode::new(0, 1), Timecode::MAX);
        assert_eq!(Timecode::new(u64::MAX, u32::MAX), Timecode::MAX);
        assert_eq!(Timecode::new_ns(u128::MAX), Timecode::MAX);
        assert_eq!(Timecode::new_hz(0.0), Timecode::MAX);
        assert_eq!(Timecode::new_secs(-1.5), Timecode::zero());
        assert_eq!(Timecode::new_secs(f64::NAN), Timecode::zero());
    }

    /// Serde can build a value whose `nanos` holds whole seconds.
    #[test]
    fn serde_keeps_the_value_and_its_order() {
        let exact = Timecode::new_ns(NOW + 1);
        let text = serde_json::to_string(&exact).unwrap();
        assert_eq!(text, r#"{"secs":1798000000,"nanos":1}"#);
        assert_eq!(serde_json::from_str::<Timecode>(&text).unwrap(), exact);

        let carried: Timecode = serde_json::from_str(r#"{"secs":1,"nanos":2000000000}"#).unwrap();
        assert_eq!(carried, Timecode::new(3, 0));
        assert!(carried < Timecode::new(3, 1));
    }
}
