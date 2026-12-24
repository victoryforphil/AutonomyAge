# vs-wtf

The Victory Suite time library.

A very-skilled engineer once gave me solid advice to "never make your own time
library" and to "just use the native ones". This is solid advice. Do this.

Anyways, heres my own time library :)

Provides `Timepoint`, `Timespan` and `Timecode`, and a coordinate transform
buffer. Part of the Victory Suite.

```sh
cargo add vs-wtf
```

## Time

```rust
use vs_wtf::{Timepoint, Timespan};

fn main() {
    let start = Timepoint::new_ns(1_798_000_000_000_000_000);
    let end = start.clone() + Timespan::new_ns(100);
    assert_eq!((end - start).ns(), 100);
}
```

- Comparison, addition and subtraction are exact in integer nanoseconds.
- Values are unsigned. A subtraction that would be negative gives zero.
  `Timecode::checked_sub` gives `None` instead.
- Addition and constructors stop at `Timecode::MAX`.
- Float constructors truncate below 1 ns and turn negative values into zero.
  Use `new_ns` for exact values.

## Transforms

`vs_wtf::transforms` stores a tree of coordinate frames over time and answers
"where is this point in that frame, at this time", as ROS `tf2` does.

```rust
use vs_wtf::transforms::{Kind, LookupTime, Stamp, TfBuffer, Transform, TransformSample};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut tf = TfBuffer::default();
    let mount = TransformSample {
        parent: "base_link".into(),
        child: "laser".into(),
        stamp: Stamp::new(0, 0),
        transform: Transform {
            translation: [0.2, 0.0, 0.3],
            ..Transform::IDENTITY
        },
    };
    tf.insert(mount, Kind::Static)?;

    let lookup = tf.lookup("base_link", "laser", LookupTime::Latest)?;
    println!("{:?}", lookup.transform.apply([1.0, 0.0, 0.0]));
    Ok(())
}
```

- `Kind::Dynamic` samples keep a history (10 s and 10,000 samples per frame by
  default) and are interpolated. `Kind::Static` holds at every time.
- `Stamp` is exact `i64` nanoseconds. Convert a `Timepoint` with
  `Stamp::try_from`.
- A new parent for a frame drops that frame's history. `tf2` keeps it.
- A backward jump in stamps, such as a looping replay, resets dynamic
  transforms. Jumps of 1 s or less are not detected.
- `LookupQueue` holds requests that have no answer yet. It has no timeout.
- The number of frame names has no bound.
- There is no velocity, covariance or serialization.
