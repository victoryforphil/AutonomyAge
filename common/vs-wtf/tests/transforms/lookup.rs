use std::f64::consts::FRAC_PI_8;

use crate::common::*;
use vs_wtf::transforms::{Kind, LookupTime, TfBuffer, Transform};

/// `map -> base_link` moves from (1, 0) facing +x to (3, 4) facing +y.
fn harness() -> TfBuffer {
    let mut tf = static_mounts();
    let first = sample("map", "base_link", ms(1000), [1.0, 0.0, 0.0], NO_ROTATION);
    let second = sample("map", "base_link", ms(2000), [3.0, 4.0, 0.0], YAW_90);
    tf.insert(first, Kind::Dynamic).unwrap();
    tf.insert(second, Kind::Dynamic).unwrap();
    tf
}

#[test]
fn composes_dynamic_and_static_at_a_sample() {
    let lookup = harness()
        .lookup("map", "laser", LookupTime::At(ms(2000)))
        .unwrap();
    // The laser offset (0.2, 0, 0.3) turned 90 degrees is (0, 0.2, 0.3).
    assert_close(&lookup.transform.translation, &[3.0, 4.2, 0.3]);
    assert_close(&lookup.transform.rotation, &YAW_90);
    assert_close(&lookup.transform.apply([1.0, 0.0, 0.0]), &[3.0, 5.2, 0.3]);
}

#[test]
fn interpolates_translation_and_rotation() {
    let lookup = harness()
        .lookup("map", "base_link", LookupTime::At(ms(1500)))
        .unwrap();
    assert_close(&lookup.transform.translation, &[2.0, 2.0, 0.0]);
    // Yaw 45 degrees.
    let half = FRAC_PI_8;
    assert_close(
        &lookup.transform.rotation,
        &[0.0, 0.0, half.sin(), half.cos()],
    );
}

#[test]
fn interpolation_takes_the_shorter_arc() {
    let mut tf = TfBuffer::default();
    let negated = YAW_90.map(|v| -v);
    tf.insert(sample("a", "b", ms(0), [0.0; 3], YAW_90), Kind::Dynamic)
        .unwrap();
    tf.insert(sample("a", "b", ms(100), [0.0; 3], negated), Kind::Dynamic)
        .unwrap();
    let lookup = tf.lookup("a", "b", LookupTime::At(ms(50))).unwrap();
    assert_close(&lookup.transform.apply([1.0, 0.0, 0.0]), &[0.0, 1.0, 0.0]);
}

#[test]
fn inverts_and_crosses_between_branches() {
    let tf = harness();
    let at = LookupTime::At(ms(2000));
    let inverse = tf.lookup("base_link", "map", at).unwrap().transform;
    // The map origin is 3 m along -x and 4 m along -y, seen facing +y.
    assert_close(&inverse.translation, &[-4.0, 3.0, 0.0]);

    let between = tf.lookup("camera", "laser", at).unwrap().transform;
    assert_close(&between.translation, &[-0.1, 0.0, -0.2]);

    let identity = tf.lookup("laser", "laser", at).unwrap().transform;
    assert_eq!(identity, Transform::IDENTITY);
}

#[test]
fn latest_is_the_newest_time_all_dynamic_edges_share() {
    let mut tf = harness();
    for (stamp, x) in [(500, 0.0), (1500, 10.0)] {
        let odom = sample("world", "map", ms(stamp), [x, 0.0, 0.0], NO_ROTATION);
        tf.insert(odom, Kind::Dynamic).unwrap();
    }
    let lookup = tf.lookup("world", "base_link", LookupTime::Latest).unwrap();
    assert_eq!(lookup.stamp, Some(ms(1500)));
    assert_close(&lookup.transform.translation, &[12.0, 2.0, 0.0]);
}

#[test]
fn static_transforms_hold_at_any_time() {
    let tf = static_mounts();
    let lookup = tf
        .lookup("base_link", "camera", LookupTime::Latest)
        .unwrap();
    assert_eq!(lookup.stamp, None);
    let lookup = tf
        .lookup("base_link", "camera", LookupTime::At(ms(99_000)))
        .unwrap();
    assert_close(&lookup.transform.translation, &[0.3, 0.0, 0.5]);
}

#[test]
fn leading_slashes_are_ignored() {
    let lookup = harness().lookup("/map", "base_link", LookupTime::Latest);
    assert!(lookup.is_ok());
}
