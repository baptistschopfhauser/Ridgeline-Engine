//! Vertical swept box tests. Intersect the permitted center-height intervals
//! of the two sets of face normals and the nine edge cross products.
use crate::Object;
type V = [f64; 3];
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross([a, b, c]: V, [x, y, z]: V) -> V {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
pub struct Bounds {
    pub(crate) axes: [V; 3],
    half: V,
    p: V,
    extent: V,
}
impl Bounds {
    pub fn new(o: &Object) -> Self {
        let (s, c) = o.rotation.to_radians().sin_cos();
        let [(a, b), (e, f)] = o.tilt.map(|t| t.to_radians().sin_cos());
        let axes = [
            [f * c, e, f * s],
            [-e * b * c - a * s, f * b, -e * b * s + a * c],
            [e * a * c - b * s, -f * a, e * a * s + b * c],
        ];
        let half = o.scale.map(|x| x * 0.5);
        let extent = std::array::from_fn(|j| (0..3).map(|k| half[k] * axes[k][j].abs()).sum());
        Self {
            axes,
            half,
            p: o.position,
            extent,
        }
    }
    fn radius(&self, axis: V) -> f64 {
        (0..3)
            .map(|k| self.half[k] * dot(self.axes[k], axis).abs())
            .sum()
    }
    pub fn floor(&self) -> f64 {
        self.extent[1]
    }
    pub fn support(&self, other: &Self) -> Option<f64> {
        let diff = [self.p[0] - other.p[0], 0., self.p[2] - other.p[2]];
        if [0, 2]
            .into_iter()
            .any(|k| diff[k].abs() >= self.extent[k] + other.extent[k])
        {
            return None;
        }
        let mut low = f64::NEG_INFINITY;
        let mut high = f64::INFINITY;
        let edges = self
            .axes
            .into_iter()
            .flat_map(|u| other.axes.map(|v| cross(u, v)));
        for axis in self.axes.into_iter().chain(other.axes).chain(edges) {
            if dot(axis, axis) < 1e-18 {
                continue;
            }
            let span = self.radius(axis) + other.radius(axis);
            let d = dot(diff, axis);
            if axis[1].abs() < 1e-10 {
                if d.abs() >= span - 1e-10 {
                    return None;
                }
            } else {
                let a = (-span - d) / axis[1];
                let b = (span - d) / axis[1];
                low = low.max(a.min(b));
                high = high.min(a.max(b));
                if low > high {
                    return None;
                }
            }
        }
        Some(other.p[1] + high)
    }
}
