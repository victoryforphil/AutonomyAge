use crate::common::*;
use vs_wtf::transforms::{Kind, LookupError, LookupQueue, LookupTime, QueueError, Stamp, TfBuffer};

fn drive(tf: &mut TfBuffer, stamp: Stamp, x: f64) {
    let step = sample("map", "base_link", stamp, [x, 0.0, 0.0], NO_ROTATION);
    tf.insert(step, Kind::Dynamic).unwrap();
}

/// A sensor message stamped microseconds after the transform it needs.
#[test]
fn a_stamp_just_after_the_transform_waits_for_the_next_one() {
    let mut tf = static_mounts();
    drive(&mut tf, ms(1000), 1.0);
    // 20 us after the transform.
    let cloud = Stamp(ms(1000).0 + 20_000);

    let error = tf.lookup("map", "base_link", LookupTime::At(cloud));
    assert!(matches!(
        error,
        Err(LookupError::ExtrapolationFuture { .. })
    ));

    let mut queue = LookupQueue::new(10);
    let at = LookupTime::At(cloud);
    assert_eq!(queue.push(&tf, "map", "base_link", at, "cloud"), None);
    assert!(queue.poll(&tf).is_empty());

    drive(&mut tf, ms(1050), 2.0);
    let resolved = queue.poll(&tf);
    let lookup = resolved[0].result.as_ref().unwrap();
    assert_eq!(lookup.stamp, Some(cloud));
    // 20 us into a 50 ms step of 1 m is 0.4 mm.
    assert_close(&lookup.transform.translation, &[1.0004, 0.0, 0.0]);
    assert!(queue.is_empty());
}

#[test]
fn a_shared_stamp_resolves_at_once() {
    let mut tf = static_mounts();
    drive(&mut tf, ms(1000), 1.0);
    let lookup = tf.lookup("map", "base_link", LookupTime::At(ms(1000)));
    assert_close(&lookup.unwrap().transform.translation, &[1.0, 0.0, 0.0]);
}

#[test]
fn waits_for_unknown_frames_and_gives_up_on_the_past() {
    let mut tf = TfBuffer::default();
    let mut queue = LookupQueue::new(10);
    let early = LookupTime::At(ms(500));
    let good = LookupTime::At(ms(1000));
    assert_eq!(queue.push(&tf, "map", "base_link", early, 1), None);
    assert_eq!(queue.push(&tf, "map", "base_link", good, 2), None);
    assert!(queue.poll(&tf).is_empty());

    drive(&mut tf, ms(1000), 0.0);
    let resolved = queue.poll(&tf);
    assert!(matches!(
        resolved[0].result,
        Err(QueueError::Lookup(LookupError::ExtrapolationPast { .. }))
    ));
    assert_eq!(resolved[1].item, 2);
    assert!(resolved[1].result.is_ok());
}

#[test]
fn a_full_queue_returns_the_oldest_payload() {
    let tf = TfBuffer::default();
    let mut queue = LookupQueue::new(2);
    let dropped: Vec<_> = (1..=3)
        .map(|n| queue.push(&tf, "map", "base_link", LookupTime::Latest, n))
        .collect();
    assert_eq!(dropped, [None, None, Some(1)]);
    assert_eq!(queue.len(), 2);
}

#[test]
fn a_reset_fails_stamped_requests_and_keeps_latest_ones() {
    let mut tf = TfBuffer::default();
    drive(&mut tf, ms(60_000), 0.0);
    let mut queue = LookupQueue::new(10);
    let stamped = LookupTime::At(ms(60_010));
    assert_eq!(
        queue.push(&tf, "map", "base_link", stamped, "stamped"),
        None
    );
    assert_eq!(
        queue.push(&tf, "map", "odom", LookupTime::Latest, "latest"),
        None
    );

    for stamp in [100, 600, 1100] {
        drive(&mut tf, ms(stamp), 0.0);
    }
    let resolved = queue.poll(&tf);
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].result, Err(QueueError::TimeReset));
    assert_eq!(queue.len(), 1);
}
