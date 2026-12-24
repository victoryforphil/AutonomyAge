//! Coordinate frame transforms over time, as ROS `tf2` does them.
//!
//! [`TfBuffer`] takes [`TransformSample`]s and answers "what maps a point in
//! frame `source` into frame `target`" at a stamp or at the latest common time.
//! [`LookupQueue`] holds lookups that cannot be answered yet.
//!
//! The buffer has no I/O, threads or async runtime. Translations are in metres
//! and rotations are unit quaternions in `[x, y, z, w]` order. It interpolates
//! between samples and never extrapolates.
//!
//! ```
//! use vs_wtf::transforms::{Kind, LookupTime, Stamp, TfBuffer, Transform, TransformSample};
//!
//! let mut tf = TfBuffer::default();
//! let mount = TransformSample {
//!     parent: "base_link".into(),
//!     child: "laser".into(),
//!     stamp: Stamp::new(0, 0),
//!     transform: Transform {
//!         translation: [0.2, 0.0, 0.3],
//!         ..Transform::IDENTITY
//!     },
//! };
//! tf.insert(mount, Kind::Static)?;
//!
//! let lookup = tf.lookup("base_link", "laser", LookupTime::Latest)?;
//! assert_eq!(lookup.transform.apply([1.0, 0.0, 0.0]), [1.2, 0.0, 0.3]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod buffer;
mod error;
mod math;
mod queue;
mod time;

pub use buffer::{Config, FrameInfo, Inserted, Kind, Lookup, TfBuffer, TransformSample};
pub use error::{InsertError, LookupError};
pub use math::Transform;
pub use queue::{LookupQueue, QueueError, Resolved};
pub use time::{LookupTime, Stamp};
