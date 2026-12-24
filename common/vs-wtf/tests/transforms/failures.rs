use std::time::Duration;

use crate::common::*;
use vs_wtf::transforms::{
    Config, InsertError, Inserted, Kind, LookupError, LookupTime, Stamp, TfBuffer,
};
use vs_wtf::Timepoint;

fn drive(tf: &mut TfBuffer, stamp: i64) -> Result<Inserted, InsertError> {
    let step = sample("map", "base_link", ms(stamp), [1.0, 0.0, 0.0], NO_ROTATION);
    tf.insert(step, Kind::Dynamic)
}

#[test]
fn names_the_unknown_frame() {
    let error = static_mounts()
        .lookup("base_link", "lidar", LookupTime::Latest)
        .unwrap_err();
    assert_eq!(error.to_string(), "unknown frame 'lidar'");
}

#[test]
fn names_both_trees_when_disconnected() {
    let mut tf = static_mounts();
    let other = sample("odom", "wheel", ms(0), [0.0; 3], NO_ROTATION);
    tf.insert(other, Kind::Static).unwrap();
    let error = tf.lookup("laser", "wheel", LookupTime::Latest).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no connection between 'laser' (tree 'base_link') and 'wheel' (tree 'odom')"
    );
}

#[test]
fn extrapolation_reports_the_available_range() {
    let mut tf = static_mounts();
    drive(&mut tf, 1000).unwrap();
    drive(&mut tf, 2000).unwrap();

    let past = tf
        .lookup("map", "laser", LookupTime::At(ms(999)))
        .unwrap_err();
    assert!(!past.may_resolve_later());
    assert_eq!(
        past.to_string(),
        "extrapolation into the past: 0.999000000 requested, \
         'map' to 'base_link' covers 1.000000000 to 2.000000000"
    );

    let future = tf
        .lookup("laser", "map", LookupTime::At(ms(2001)))
        .unwrap_err();
    assert!(matches!(
        future,
        LookupError::ExtrapolationFuture { requested, newest, .. }
            if requested == ms(2001) && newest == ms(2000)
    ));
}

#[test]
fn latest_fails_when_histories_do_not_overlap() {
    let mut tf = TfBuffer::default();
    drive(&mut tf, 5000).unwrap();
    let old = sample("world", "map", ms(1000), [0.0; 3], NO_ROTATION);
    tf.insert(old, Kind::Dynamic).unwrap();
    let error = tf.lookup("world", "base_link", LookupTime::Latest);
    assert!(matches!(error, Err(LookupError::NoCommonTime { .. })));
}

#[test]
fn no_common_time_names_the_edge_that_stopped() {
    let mut tf = TfBuffer::default();
    let held = sample("base_link", "cup", ms(1000), [0.0; 3], NO_ROTATION);
    tf.insert(held, Kind::Dynamic).unwrap();
    for stamp in (1000..=15_000).step_by(500) {
        drive(&mut tf, stamp).unwrap();
    }
    let error = tf.lookup("map", "cup", LookupTime::Latest).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no common time: 'base_link' to 'cup' has no data after 1.000000000, \
         'map' to 'base_link' starts at 5.000000000"
    );
}

#[test]
fn refuses_cycles_and_kind_changes() {
    let mut tf = static_mounts();
    drive(&mut tf, 0).unwrap();

    let cycle = sample("laser", "map", ms(0), [0.0; 3], NO_ROTATION);
    let error = tf.insert(cycle, Kind::Static).unwrap_err();
    assert!(matches!(error, InsertError::Cycle { .. }), "{error}");

    let own = sample("x", "x", ms(0), [0.0; 3], NO_ROTATION);
    let error = tf.insert(own, Kind::Static).unwrap_err();
    assert!(matches!(error, InsertError::Cycle { .. }), "{error}");

    let switched = sample("base_link", "laser", ms(0), [0.0; 3], NO_ROTATION);
    let error = tf.insert(switched, Kind::Dynamic).unwrap_err();
    assert!(matches!(error, InsertError::KindChanged { .. }), "{error}");
}

#[test]
fn a_new_parent_replaces_the_history_of_the_child() {
    let mut tf = static_mounts();
    drive(&mut tf, 1000).unwrap();
    let cup = |parent, stamp, x| sample(parent, "cup", ms(stamp), [x, 0.0, 0.0], NO_ROTATION);
    tf.insert(cup("map", 1000, 5.0), Kind::Dynamic).unwrap();

    // Picked up: the cup now hangs off the laser.
    tf.insert(cup("laser", 1500, 0.1), Kind::Dynamic).unwrap();
    let latest = tf.lookup("base_link", "cup", LookupTime::Latest).unwrap();
    assert_close(&latest.transform.translation, &[0.3, 0.0, 0.3]);
    let before = tf.lookup("laser", "cup", LookupTime::At(ms(1000)));
    assert!(matches!(before, Err(LookupError::ExtrapolationPast { .. })));

    // A late sample from the old parent changes nothing.
    let tree = tf.frames();
    let late = tf.insert(cup("map", 1200, 5.0), Kind::Dynamic);
    assert!(
        matches!(late, Err(InsertError::Outdated { .. })),
        "{late:?}"
    );
    assert_eq!(tf.frames(), tree);

    // Bolted down: a new parent may also change the kind.
    tf.insert(cup("base_link", 0, 1.0), Kind::Static).unwrap();
    let fixed = tf.lookup("base_link", "cup", LookupTime::Latest).unwrap();
    assert_close(&fixed.transform.translation, &[1.0, 0.0, 0.0]);
}

#[test]
fn refuses_unusable_samples() {
    let mut tf = TfBuffer::default();
    for (translation, rotation) in [
        ([f64::NAN, 0.0, 0.0], NO_ROTATION),
        ([0.0; 3], [0.0; 4]),
        ([0.0; 3], [0.0, 0.0, 0.0, 2.0]),
    ] {
        let bad = sample("a", "b", ms(0), translation, rotation);
        let error = tf.insert(bad, Kind::Dynamic).unwrap_err();
        assert!(matches!(error, InsertError::InvalidTransform { .. }));
    }
    let unnamed = sample("/", "b", ms(0), [0.0; 3], NO_ROTATION);
    assert_eq!(
        tf.insert(unnamed, Kind::Dynamic),
        Err(InsertError::EmptyFrame)
    );
    assert!(tf.frames().is_empty());
}

#[test]
fn refuses_translations_that_could_overflow() {
    let mut tf = TfBuffer::default();
    let huge = sample("a", "b", ms(0), [1.7e308, 0.0, 0.0], NO_ROTATION);
    let error = tf.insert(huge, Kind::Static).unwrap_err();
    assert_eq!(
        error.to_string(),
        "transform of 'b' translation is out of range"
    );
}

#[test]
fn history_is_bounded_by_duration_and_count() {
    let mut tf = TfBuffer::default();
    for stamp in (0..=15_000).step_by(500) {
        drive(&mut tf, stamp).unwrap();
    }
    assert_eq!(tf.frames()[0].range, Some((ms(5000), ms(15_000))));

    let mut tf = TfBuffer::new(Config {
        max_samples: 3,
        ..Config::default()
    });
    for stamp in [700, 800, 900] {
        drive(&mut tf, stamp).unwrap();
    }
    // Within the jump threshold, but the full history has no room for it.
    let error = drive(&mut tf, 100).unwrap_err();
    assert!(matches!(error, InsertError::Outdated { .. }), "{error}");
    assert_eq!(tf.frames()[0].range, Some((ms(700), ms(900))));
    drive(&mut tf, 1000).unwrap();
    assert_eq!(tf.frames()[0].range, Some((ms(800), ms(1000))));
}

#[test]
fn refuses_samples_older_than_a_short_history() {
    let mut tf = TfBuffer::new(Config {
        history: Duration::from_millis(100),
        ..Config::default()
    });
    drive(&mut tf, 1000).unwrap();
    let error = drive(&mut tf, 500).unwrap_err();
    assert!(matches!(error, InsertError::Outdated { .. }), "{error}");
}

#[test]
fn slightly_late_samples_are_sorted_in() {
    let mut tf = TfBuffer::default();
    drive(&mut tf, 2000).unwrap();
    assert_eq!(drive(&mut tf, 1500), Ok(Inserted::Stored));
    assert_eq!(tf.frames()[0].range, Some((ms(1500), ms(2000))));
}

#[test]
fn the_tree_can_change_after_a_jump() {
    let mut tf = TfBuffer::default();
    drive(&mut tf, 60_000).unwrap();
    tf.clear_dynamic();
    let reversed = sample("base_link", "map", ms(0), [0.0; 3], NO_ROTATION);
    assert!(tf.insert(reversed, Kind::Dynamic).is_ok());
}

#[test]
fn lists_the_tree() {
    let mut tf = static_mounts();
    drive(&mut tf, 0).unwrap();
    let tree: Vec<_> = tf
        .frames()
        .into_iter()
        .map(|f| (f.name, f.parent, f.kind))
        .collect();
    let link = |name: &str, parent: &str, kind| (name.into(), Some(parent.into()), Some(kind));
    assert_eq!(
        tree,
        [
            link("base_link", "map", Kind::Dynamic),
            link("camera", "base_link", Kind::Static),
            link("laser", "base_link", Kind::Static),
            ("map".into(), None, None),
        ]
    );
}

#[test]
fn stamps_format_as_seconds() {
    assert_eq!(Stamp::new(12, 5).to_string(), "12.000000005");
    assert_eq!(Stamp(-1).to_string(), "-0.000000001");
}

#[test]
fn converts_a_timepoint_without_loss() {
    // 100 ns apart at a current date, which `f64` seconds cannot tell apart.
    for ns in [1_798_000_000_000_000_000_u128, 1_798_000_000_000_000_100] {
        let stamp = Stamp::try_from(Timepoint::new_ns(ns)).unwrap();
        assert_eq!(u128::try_from(stamp.0), Ok(ns));
    }
    assert!(Stamp::try_from(Timepoint::new_ns(u128::from(u64::MAX))).is_err());
}
