//! Backward time: what is reset, and what is left alone.

use crate::common::*;
use vs_wtf::transforms::{
    InsertError, Inserted, Kind, LookupError, LookupQueue, LookupTime, QueueError, TfBuffer,
};

fn feed(tf: &mut TfBuffer, parent: &str, child: &str, stamp: i64) -> Result<Inserted, InsertError> {
    let step = sample(parent, child, ms(stamp), [1.0, 0.0, 0.0], NO_ROTATION);
    tf.insert(step, Kind::Dynamic)
}

/// `world -> map -> base_link` dynamic at 60 s, `base_link -> laser` static.
fn running() -> TfBuffer {
    let mut tf = static_mounts();
    feed(&mut tf, "world", "map", 60_000).unwrap();
    feed(&mut tf, "map", "base_link", 60_000).unwrap();
    tf
}

#[test]
fn a_refused_sample_changes_nothing() {
    for (parent, child) in [("base_link", "base_link"), ("laser", "base_link")] {
        let mut tf = running();
        let before = tf.frames();
        let refused = feed(&mut tf, parent, child, 100);
        assert!(
            matches!(refused, Err(InsertError::Cycle { .. })),
            "{refused:?}"
        );
        assert_eq!(tf.frames(), before);
    }
}

#[test]
fn one_transform_going_back_restarts_only_itself() {
    let mut tf = running();
    let rewound = Inserted::Rewound {
        from: ms(60_000),
        to: ms(100),
    };
    assert_eq!(feed(&mut tf, "map", "base_link", 100), Ok(rewound));
    assert!(tf.lookup("map", "laser", LookupTime::At(ms(100))).is_ok());
    assert!(tf
        .lookup("world", "map", LookupTime::At(ms(60_000)))
        .is_ok());
}

#[test]
fn a_bag_loop_resets_the_transforms_that_did_not_come_back() {
    let mut tf = running();
    for stamp in [100, 600] {
        feed(&mut tf, "map", "base_link", stamp).unwrap();
    }
    let reset = Inserted::TimeReset {
        from: ms(60_000),
        to: ms(100),
    };
    assert_eq!(feed(&mut tf, "map", "base_link", 1100), Ok(reset));

    let gone = tf.lookup("world", "laser", LookupTime::Latest);
    assert!(matches!(gone, Err(LookupError::Disconnected { .. })));
    assert!(tf.lookup("map", "laser", LookupTime::At(ms(600))).is_ok());
}

#[test]
fn a_loop_of_every_transform_resets_and_repeats() {
    let mut tf = TfBuffer::default();
    for round in 0..3 {
        let mut resets = 0;
        for stamp in (0..=5000).step_by(100) {
            for (parent, child) in [("world", "map"), ("map", "base_link")] {
                let outcome = feed(&mut tf, parent, child, stamp).unwrap();
                resets += usize::from(matches!(outcome, Inserted::TimeReset { .. }));
            }
        }
        assert_eq!(resets, usize::from(round > 0), "round {round}");
        assert!(tf
            .lookup("world", "base_link", LookupTime::At(ms(5000)))
            .is_ok());
    }
}

#[test]
fn two_clocks_on_one_transform_never_reset_the_others() {
    let mut tf = TfBuffer::default();
    let mut queue = LookupQueue::new(1);
    let waiting = LookupTime::At(ms(1_000_000));
    assert_eq!(queue.push(&tf, "world", "map", waiting, ()), None);
    for round in 0..100 {
        let now = 10_000 + round * 100;
        feed(&mut tf, "world", "map", now).unwrap();
        // The same transform from two machines, 2 s apart.
        for stamp in [now, now - 2000] {
            let outcome = feed(&mut tf, "map", "base_link", stamp).unwrap();
            assert!(
                !matches!(outcome, Inserted::TimeReset { .. }),
                "round {round}"
            );
        }
    }
    assert_eq!(tf.frames()[1].name, "map");
    assert_eq!(tf.frames()[1].range, Some((ms(10_000), ms(19_900))));
    assert!(queue.poll(&tf).is_empty());
}

/// The slower clock publishes often enough to look like a reset on its own.
#[test]
fn a_slow_second_clock_resets_at_most_once() {
    let mut tf = TfBuffer::default();
    let mut resets = 0;
    for round in 0..100 {
        let now = 100_000 + round * 2000;
        feed(&mut tf, "world", "map", now).unwrap();
        feed(&mut tf, "map", "base_link", now).unwrap();
        for step in 1..20 {
            let outcome = feed(&mut tf, "map", "base_link", now - 5000 + step * 100).unwrap();
            resets += usize::from(matches!(outcome, Inserted::TimeReset { .. }));
        }
    }
    assert!(resets <= 1, "{resets} resets");
}

#[test]
fn a_reset_fails_only_the_requests_from_the_old_time() {
    let mut tf = running();
    let mut queue = LookupQueue::new(10);
    let old = LookupTime::At(ms(60_010));
    assert_eq!(queue.push(&tf, "map", "base_link", old, "old"), None);
    feed(&mut tf, "map", "base_link", 100).unwrap();
    let new = LookupTime::At(ms(1150));
    assert_eq!(queue.push(&tf, "map", "base_link", new, "new"), None);
    for stamp in [600, 1100] {
        feed(&mut tf, "map", "base_link", stamp).unwrap();
    }
    let resolved = queue.poll(&tf);
    assert_eq!(resolved.len(), 1);
    assert_eq!(
        (resolved[0].item, &resolved[0].result),
        ("old", &Err(QueueError::TimeReset))
    );
    feed(&mut tf, "map", "base_link", 1200).unwrap();
    assert!(queue.poll(&tf)[0].result.is_ok());
}
