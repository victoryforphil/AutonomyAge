use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use super::{InsertError, LookupError, LookupTime, Stamp, Transform};

/// One transform of `child` in `parent`, the content of a `TransformStamped`.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformSample {
    pub parent: String,
    pub child: String,
    /// Ignored for static transforms.
    pub stamp: Stamp,
    pub transform: Transform,
}

/// Which topic a sample came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `/tf`: kept as a history and interpolated.
    Dynamic,
    /// `/tf_static`: one value, valid at every time.
    Static,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// History kept per dynamic transform, measured back from its newest stamp.
    pub history: Duration,
    /// Upper bound on samples per dynamic transform, whatever their spacing.
    pub max_samples: usize,
    /// A dynamic sample this much older than the newest one of the same
    /// transform means that transform's time went backwards. See
    /// [`Inserted`] for when this resets the other transforms too.
    pub jump_threshold: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            history: Duration::from_secs(10),
            max_samples: 10_000,
            jump_threshold: Duration::from_secs(1),
        }
    }
}

/// What [`TfBuffer::insert`] did with an accepted sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inserted {
    Stored,
    /// Time went backwards for this transform, so its history restarted at
    /// this sample. Other transforms are untouched.
    Rewound {
        from: Stamp,
        to: Stamp,
    },
    /// The rewind that started at `to` is now confirmed as a bag loop or
    /// simulation reset: dynamic transforms still holding data from before it
    /// were dropped. Confirmation needs `jump_threshold` of new stamps with no
    /// sample from the old time in between.
    TimeReset {
        from: Stamp,
        to: Stamp,
    },
}

/// A backward jump seen on one transform, not yet known to affect them all.
#[derive(Clone, Copy, Debug)]
struct Rewind {
    from: Stamp,
    start: Stamp,
    /// Newest stamp accepted since `start`.
    now: Stamp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lookup {
    /// Maps a point in the source frame into the target frame.
    pub transform: Transform,
    /// The time evaluated. `None` for `Latest` over static transforms only.
    pub stamp: Option<Stamp>,
}

/// One node of the frame tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameInfo {
    pub name: String,
    /// `None` for a root.
    pub parent: Option<String>,
    /// Kind of the transform to the parent. `None` for a root.
    pub kind: Option<Kind>,
    /// Oldest and newest stored stamps of a dynamic transform.
    pub range: Option<(Stamp, Stamp)>,
}

#[derive(Debug)]
struct Edge {
    parent: String,
    data: Data,
}

#[derive(Debug)]
enum Data {
    Static(Transform),
    /// Sorted by stamp, never empty.
    Dynamic(VecDeque<(Stamp, Transform)>),
}

impl Data {
    fn kind(&self) -> Kind {
        match self {
            Data::Static(_) => Kind::Static,
            Data::Dynamic(_) => Kind::Dynamic,
        }
    }

    fn range(&self) -> Option<(Stamp, Stamp)> {
        match self {
            Data::Static(_) => None,
            Data::Dynamic(samples) => Some((samples.front()?.0, samples.back()?.0)),
        }
    }

    /// `stamp` must be within `range()`.
    fn at(&self, stamp: Option<Stamp>) -> Transform {
        match self {
            Data::Static(transform) => *transform,
            Data::Dynamic(samples) => {
                let stamp = stamp.expect("a dynamic transform is evaluated at a time");
                let next = samples.partition_point(|(s, _)| *s < stamp);
                let (end, to) = samples[next];
                if end == stamp {
                    return to;
                }
                let (start, from) = samples[next - 1];
                let ratio = stamp.since(start).as_secs_f64() / end.since(start).as_secs_f64();
                from.interpolate(&to, ratio)
            }
        }
    }
}

/// The frame tree with its transform history.
///
/// Leading slashes of frame ids are ignored, as tf2 does.
#[derive(Debug, Default)]
pub struct TfBuffer {
    config: Config,
    /// Every frame ever named. Roots have no edge.
    frames: BTreeMap<String, Option<Edge>>,
    rewind: Option<Rewind>,
    /// Per child, the stamp its latest rewind came from.
    rewound_from: BTreeMap<String, Stamp>,
    /// Children seen returning to the old time after a rewind, as happens with
    /// two publishers on different clocks. They cannot start a reset.
    two_clocks: BTreeSet<String>,
    resets: u64,
    /// After the last reset, stamps beyond this belong to the old time.
    /// `None` if the reset made every stamp suspect.
    reset_cutoff: Option<Stamp>,
}

impl TfBuffer {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// Stores one sample.
    ///
    /// A sample that names a new parent moves `child` and drops its history, so
    /// lookups at earlier times fail. This differs from `tf2`, which keeps the
    /// old parent for those times. A dynamic sample older than the newest one
    /// cannot move a frame, and no sample may create a cycle.
    pub fn insert(&mut self, sample: TransformSample, kind: Kind) -> Result<Inserted, InsertError> {
        let parent = frame_id(&sample.parent).to_owned();
        let child = frame_id(&sample.child).to_owned();
        if parent.is_empty() || child.is_empty() {
            return Err(InsertError::EmptyFrame);
        }
        let transform =
            sample
                .transform
                .validated()
                .map_err(|reason| InsertError::InvalidTransform {
                    child: child.clone(),
                    reason,
                })?;
        let stamp = sample.stamp;

        // Every check comes before the first change, so that a refused sample
        // leaves the buffer as it was.
        let previous = self.newest(&child);
        let rewinds = kind == Kind::Dynamic
            && previous.is_some_and(|n| n.since(stamp) > self.config.jump_threshold);
        let reparents = self.edge(&child).is_some_and(|e| e.parent != parent);
        match self.edge(&child) {
            // A rewinding or reparented transform is replaced, not extended.
            Some(edge) if !rewinds && !reparents => {
                if edge.data.kind() != kind {
                    return Err(InsertError::KindChanged { child });
                }
                if let Some(newest) = previous.filter(|_| self.would_discard(edge, stamp)) {
                    return Err(InsertError::Outdated {
                        child,
                        stamp,
                        newest,
                    });
                }
            }
            _ => {
                // A late sample from the old parent must not undo a newer one.
                if let Some(newest) =
                    previous.filter(|n| !rewinds && kind == Kind::Dynamic && stamp < *n)
                {
                    return Err(InsertError::Outdated {
                        child,
                        stamp,
                        newest,
                    });
                }
                if self.chain(&parent).contains(&child.as_str()) {
                    return Err(InsertError::Cycle { parent, child });
                }
            }
        }

        if rewinds || reparents {
            self.frames.insert(child.clone(), None);
        }
        self.store(parent, child.clone(), stamp, transform, kind);
        Ok(match kind {
            Kind::Static => Inserted::Stored,
            Kind::Dynamic => self.follow_clock(child, stamp, previous, rewinds),
        })
    }

    /// Whether the history bounds would drop a sample at `stamp` at once.
    fn would_discard(&self, edge: &Edge, stamp: Stamp) -> bool {
        let Data::Dynamic(samples) = &edge.data else {
            return false;
        };
        let (Some(&(oldest, _)), Some(&(newest, _))) = (samples.front(), samples.back()) else {
            return false;
        };
        newest.since(stamp) > self.config.history
            || (samples.len() >= self.config.max_samples.max(1) && stamp < oldest)
    }

    fn store(
        &mut self,
        parent: String,
        child: String,
        stamp: Stamp,
        transform: Transform,
        kind: Kind,
    ) {
        self.frames.entry(parent.clone()).or_default();
        let slot = self.frames.entry(child).or_default();
        let edge = slot.get_or_insert_with(|| Edge {
            parent,
            data: match kind {
                Kind::Static => Data::Static(transform),
                Kind::Dynamic => Data::Dynamic(VecDeque::new()),
            },
        });
        match &mut edge.data {
            Data::Static(current) => *current = transform,
            Data::Dynamic(samples) => {
                match samples.binary_search_by_key(&stamp, |(s, _)| *s) {
                    Ok(at) => samples[at].1 = transform,
                    Err(at) => samples.insert(at, (stamp, transform)),
                }
                let newest = samples.back().map_or(stamp, |(s, _)| *s);
                while samples.len() > self.config.max_samples.max(1)
                    || samples
                        .front()
                        .is_some_and(|(s, _)| newest.since(*s) > self.config.history)
                {
                    samples.pop_front();
                }
            }
        }
    }

    /// Decides whether an accepted dynamic sample shows that time was reset.
    ///
    /// One transform going backwards only restarts that transform. The others
    /// are dropped once new stamps keep advancing and nothing is heard from the
    /// old time, so a second clock that is still publishing vetoes the reset.
    fn follow_clock(
        &mut self,
        child: String,
        stamp: Stamp,
        previous: Option<Stamp>,
        rewinds: bool,
    ) -> Inserted {
        let threshold = self.config.jump_threshold;
        let mut outcome = Inserted::Stored;
        if let (true, Some(from)) = (rewinds, previous) {
            outcome = Inserted::Rewound { from, to: stamp };
            self.rewound_from.insert(child.clone(), from);
            if self.rewind.is_none() && !self.two_clocks.contains(&child) {
                self.rewind = Some(Rewind {
                    from,
                    start: stamp,
                    now: stamp,
                });
            }
        } else if let (Some(previous), Some(&from)) = (previous, self.rewound_from.get(&child)) {
            if stamp >= from && stamp.since(previous) > threshold {
                self.two_clocks.insert(child);
            }
        }

        let Some(mut rewind) = self.rewind.take() else {
            return outcome;
        };
        if stamp.since(rewind.now) > threshold {
            return outcome;
        }
        rewind.now = rewind.now.max(stamp);
        if rewind.now.since(rewind.start) < threshold {
            self.rewind = Some(rewind);
            return outcome;
        }
        let cutoff = rewind.now.after(threshold);
        self.drop_dynamic(|newest| newest > cutoff);
        self.reset_cutoff = Some(cutoff);
        Inserted::TimeReset {
            from: rewind.from,
            to: rewind.start,
        }
    }

    fn drop_dynamic(&mut self, stale: impl Fn(Stamp) -> bool) {
        for slot in self.frames.values_mut() {
            let newest = slot.as_ref().and_then(|e| e.data.range()).map(|r| r.1);
            if newest.is_some_and(&stale) {
                *slot = None;
            }
        }
        self.resets += 1;
    }

    /// Finds the transform that maps points in `source` into `target`.
    pub fn lookup(
        &self,
        target: &str,
        source: &str,
        time: LookupTime,
    ) -> Result<Lookup, LookupError> {
        let (target, source) = (frame_id(target), frame_id(source));
        for frame in [target, source] {
            if !self.frames.contains_key(frame) {
                return Err(LookupError::UnknownFrame {
                    frame: frame.to_owned(),
                });
            }
        }

        let to_root = self.chain(target);
        let from_root = self.chain(source);
        let Some((up_source, up_target)) = from_root
            .iter()
            .enumerate()
            .find_map(|(i, frame)| to_root.iter().position(|f| f == frame).map(|j| (i, j)))
        else {
            return Err(LookupError::Disconnected {
                target: target.to_owned(),
                target_root: to_root[to_root.len() - 1].to_owned(),
                source: source.to_owned(),
                source_root: from_root[from_root.len() - 1].to_owned(),
            });
        };
        // The frames below the common ancestor, each standing for its edge.
        let target_path = &to_root[..up_target];
        let source_path = &from_root[..up_source];
        let stamp = self.evaluation_time(target_path, source_path, time)?;

        let to_ancestor = |path: &[&str]| {
            path.iter()
                .filter_map(|frame| self.edge(frame))
                .fold(Transform::IDENTITY, |below, edge| {
                    edge.data.at(stamp).compose(&below)
                })
        };
        Ok(Lookup {
            transform: to_ancestor(target_path)
                .inverse()
                .compose(&to_ancestor(source_path)),
            stamp,
        })
    }

    /// All frames in name order, enough to draw or list the tree.
    pub fn frames(&self) -> Vec<FrameInfo> {
        self.frames
            .iter()
            .map(|(name, edge)| FrameInfo {
                name: name.clone(),
                parent: edge.as_ref().map(|e| e.parent.clone()),
                kind: edge.as_ref().map(|e| e.data.kind()),
                range: edge.as_ref().and_then(|e| e.data.range()),
            })
            .collect()
    }

    /// Drops dynamic transforms and keeps static ones, for a caller that knows
    /// time was reset, for example from `/clock`.
    pub fn clear_dynamic(&mut self) {
        self.drop_dynamic(|_| true);
        self.rewind = None;
        self.rewound_from.clear();
        self.reset_cutoff = None;
    }

    /// Forgets everything, for a change of data source.
    pub fn clear(&mut self) {
        self.clear_dynamic();
        self.frames.clear();
        self.two_clocks.clear();
    }

    /// Changes each time stored history is thrown away.
    pub(crate) fn resets(&self) -> u64 {
        self.resets
    }

    pub(crate) fn reset_cutoff(&self) -> Option<Stamp> {
        self.reset_cutoff
    }

    fn edge(&self, frame: &str) -> Option<&Edge> {
        self.frames.get(frame)?.as_ref()
    }

    fn newest(&self, child: &str) -> Option<Stamp> {
        Some(self.edge(child)?.data.range()?.1)
    }

    /// `frame` and its ancestors, ending at the root.
    fn chain<'a>(&'a self, frame: &'a str) -> Vec<&'a str> {
        let mut chain = vec![frame];
        let mut current = frame;
        while let Some(edge) = self.edge(current) {
            current = &edge.parent;
            chain.push(current);
        }
        chain
    }

    /// Resolves `time` and checks that every dynamic edge on the path covers it.
    fn evaluation_time(
        &self,
        target_path: &[&str],
        source_path: &[&str],
        time: LookupTime,
    ) -> Result<Option<Stamp>, LookupError> {
        let ranges: Vec<_> = target_path
            .iter()
            .chain(source_path)
            .filter_map(|child| {
                let edge = self.edge(child)?;
                let (oldest, newest) = edge.data.range()?;
                Some((edge.parent.as_str(), *child, oldest, newest))
            })
            .collect();
        let stamp = match time {
            LookupTime::At(stamp) => Some(stamp),
            LookupTime::Latest => ranges.iter().map(|r| r.3).min(),
        };
        let Some(requested) = stamp else {
            return Ok(None);
        };

        // With `Latest`, `requested` is where the edge that ends first stops.
        // If another edge starts later, name both: the one that stopped
        // updating is the likely fault, not the one that moved on.
        if time == LookupTime::Latest {
            let ends_first = ranges.iter().min_by_key(|r| r.3);
            let starts_last = ranges.iter().max_by_key(|r| r.2);
            if let (Some(&ends), Some(&starts)) = (ends_first, starts_last) {
                if starts.2 > ends.3 {
                    return Err(LookupError::NoCommonTime {
                        parent: ends.0.to_owned(),
                        child: ends.1.to_owned(),
                        newest: ends.3,
                        other_parent: starts.0.to_owned(),
                        other_child: starts.1.to_owned(),
                        other_oldest: starts.2,
                    });
                }
            }
        }

        // Report the most restrictive edge. The past comes first: it is final.
        if let Some(&(parent, child, oldest, newest)) = ranges
            .iter()
            .filter(|r| requested < r.2)
            .max_by_key(|r| r.2)
        {
            return Err(LookupError::ExtrapolationPast {
                parent: parent.to_owned(),
                child: child.to_owned(),
                requested,
                oldest,
                newest,
            });
        }
        if let Some(&(parent, child, oldest, newest)) = ranges
            .iter()
            .filter(|r| requested > r.3)
            .min_by_key(|r| r.3)
        {
            return Err(LookupError::ExtrapolationFuture {
                parent: parent.to_owned(),
                child: child.to_owned(),
                requested,
                oldest,
                newest,
            });
        }
        Ok(stamp)
    }
}

fn frame_id(id: &str) -> &str {
    id.trim_start_matches('/')
}
