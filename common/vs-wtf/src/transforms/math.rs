/// A rigid transform. `rotation` is a unit quaternion in `[x, y, z, w]` order.
///
/// As the transform of `child` in `parent`, it maps a point in `child`
/// coordinates to `parent` coordinates: rotate, then translate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translation: [f64; 3],
    pub rotation: [f64; 4],
}

impl Transform {
    pub const IDENTITY: Transform = Transform {
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
    };

    /// Maps a point from child to parent coordinates.
    pub fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        add(rotate(self.rotation, point), self.translation)
    }

    /// `self * other`: applies `other` first.
    pub fn compose(&self, other: &Transform) -> Transform {
        Transform {
            translation: self.apply(other.translation),
            rotation: normalize(multiply(self.rotation, other.rotation)),
        }
    }

    pub fn inverse(&self) -> Transform {
        let [x, y, z, w] = self.rotation;
        let rotation = [-x, -y, -z, w];
        let [tx, ty, tz] = rotate(rotation, self.translation);
        Transform {
            translation: [-tx, -ty, -tz],
            rotation,
        }
    }

    /// Linear in translation, shortest-arc slerp in rotation. `ratio` 0 is `self`.
    pub(crate) fn interpolate(&self, to: &Transform, ratio: f64) -> Transform {
        let translation = std::array::from_fn(|i| {
            self.translation[i] + (to.translation[i] - self.translation[i]) * ratio
        });
        Transform {
            translation,
            rotation: slerp(self.rotation, to.rotation, ratio),
        }
    }

    /// Normalizes the rotation, or says why the transform is unusable.
    pub(crate) fn validated(mut self) -> Result<Transform, &'static str> {
        if !self
            .translation
            .iter()
            .chain(&self.rotation)
            .all(|v| v.is_finite())
        {
            return Err("contains NaN or infinity");
        }
        // Far beyond any real scene, and small enough that no chain of
        // transforms can overflow.
        if self.translation.iter().any(|v| v.abs() > MAX_TRANSLATION) {
            return Err("translation is out of range");
        }
        // The tolerance tf2 applies to the squared norm.
        if (dot(self.rotation, self.rotation) - 1.0).abs() > 10e-3 {
            return Err("rotation quaternion is not normalized");
        }
        self.rotation = normalize(self.rotation);
        Ok(self)
    }
}

/// Metres.
const MAX_TRANSLATION: f64 = 1e12;

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn rotate([x, y, z, w]: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let axis = [x, y, z];
    let t = cross(axis, v).map(|c| 2.0 * c);
    add(add(v, t.map(|c| w * c)), cross(axis, t))
}

fn multiply([ax, ay, az, aw]: [f64; 4], [bx, by, bz, bw]: [f64; 4]) -> [f64; 4] {
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn dot(a: [f64; 4], b: [f64; 4]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn normalize(q: [f64; 4]) -> [f64; 4] {
    let norm = dot(q, q).sqrt();
    q.map(|v| v / norm)
}

fn slerp(a: [f64; 4], mut b: [f64; 4], ratio: f64) -> [f64; 4] {
    let mut cos = dot(a, b);
    // q and -q are the same rotation; pick the shorter arc.
    if cos < 0.0 {
        b = b.map(|v| -v);
        cos = -cos;
    }
    let (from, to) = if cos > 0.9995 {
        // Nearly parallel: sin(angle) is too small to divide by.
        (1.0 - ratio, ratio)
    } else {
        let angle = cos.acos();
        let sin = angle.sin();
        (
            ((1.0 - ratio) * angle).sin() / sin,
            (ratio * angle).sin() / sin,
        )
    };
    normalize(std::array::from_fn(|i| from * a[i] + to * b[i]))
}
