use std::f64::consts::FRAC_1_SQRT_2;

use vs_wtf::transforms::{Kind, Stamp, TfBuffer, Transform, TransformSample};

pub const YAW_90: [f64; 4] = [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2];
pub const NO_ROTATION: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

pub fn ms(millis: i64) -> Stamp {
    Stamp(millis * 1_000_000)
}

pub fn sample(
    parent: &str,
    child: &str,
    stamp: Stamp,
    translation: [f64; 3],
    rotation: [f64; 4],
) -> TransformSample {
    TransformSample {
        parent: parent.into(),
        child: child.into(),
        stamp,
        transform: Transform {
            translation,
            rotation,
        },
    }
}

/// A laser and a camera fixed to `base_link`.
pub fn static_mounts() -> TfBuffer {
    let mut tf = TfBuffer::default();
    for (child, translation) in [("laser", [0.2, 0.0, 0.3]), ("camera", [0.3, 0.0, 0.5])] {
        let link = sample("base_link", child, ms(0), translation, NO_ROTATION);
        tf.insert(link, Kind::Static).unwrap();
    }
    tf
}

pub fn assert_close(actual: &[f64], expected: &[f64]) {
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() < 1e-9),
        "{actual:?} != {expected:?}"
    );
}
