//! Broad phase indexes all possible yaw angles. Narrow phase uses the
//! separating axis test between the car footprint and a rotated box.
use super::{Object, Scene, runtime::Behavior};
use std::collections::HashMap;
const CELL: f64 = 16.;
const CAR_RADIUS: f64 = 2.11;
fn cell(v: f64) -> i64 {
    (v / CELL).floor() as i64
}
pub(crate) struct Index {
    bins: HashMap<(i64, i64), Vec<usize>>,
    large: Vec<usize>,
}
pub(crate) struct Car {
    pub pos: [f64; 3],
    pub sin: f64,
    pub cos: f64,
}
impl Car {
    pub fn overlaps(&self, p: [f64; 3], size: [f64; 3], yaw: f64) -> bool {
        if (self.pos[1] - p[1]).abs() >= size[1] * 0.5 + 0.5 {
            return false;
        }
        let dx = self.pos[0] - p[0];
        let dz = self.pos[2] - p[2];
        let hw = 0.5 * size[0];
        let hl = 0.5 * size[2];
        if dx.abs().max(dz.abs()) > hw + hl + CAR_RADIUS {
            return false;
        }
        let (s, c) = yaw.sin_cos();
        let a = (c * self.cos + s * self.sin).abs();
        let b = (s * self.cos - c * self.sin).abs();
        (c * dx + s * dz).abs() < hw + 0.9 * a + 1.9 * b
            && (-s * dx + c * dz).abs() < hl + 0.9 * b + 1.9 * a
            && (self.cos * dx + self.sin * dz).abs() < 0.9 + hw * a + hl * b
            && (-self.sin * dx + self.cos * dz).abs() < 1.9 + hw * b + hl * a
    }
    pub fn hits(&self, o: &Object) -> bool {
        o.surface.collision
            && o.behavior != Behavior::Pickup
            && self.overlaps(o.position, o.collision_size(), o.rotation.to_radians())
    }
}
impl Index {
    pub fn new(scene: &Scene) -> Self {
        let mut grid = Self {
            bins: HashMap::new(),
            large: Vec::new(),
        };
        for (i, o) in scene.objects.iter().enumerate() {
            if !o.surface.collision || o.behavior == Behavior::Pickup {
                continue;
            }
            let [w, _, d] = o.collision_size();
            let r = w.hypot(d) * 0.5 + CAR_RADIUS;
            let [x, _, z] = o.position;
            if r > 48. {
                grid.large.push(i);
                continue;
            }
            for a in cell(x - r)..=cell(x + r) {
                for b in cell(z - r)..=cell(z + r) {
                    grid.bins.entry((a, b)).or_default().push(i);
                }
            }
        }
        grid
    }
    pub fn blocked(&self, scene: &Scene, car: &Car) -> bool {
        self.bins
            .get(&(cell(car.pos[0]), cell(car.pos[2])))
            .into_iter()
            .flatten()
            .chain(&self.large)
            .any(|&i| scene.objects.get(i).is_some_and(|o| car.hits(o)))
    }
}
#[test]
fn grid_matches_full_scan() {
    let mut scene = Scene::default();
    for i in -28..28 {
        let mut o = scene.objects[0].clone();
        o.position = [i as f64 * 3., 1., -i as f64 * 5.];
        o.rotation = i as f64 * 13.;
        o.scale = [1., 3., 15.];
        scene.objects.push(o);
    }
    scene.objects[0].scale[0] = 800.;
    let grid = Index::new(&scene);
    for i in -600..600 {
        let t = i as f64 * 0.17;
        let (sin, cos) = t.sin_cos();
        let c = Car {
            pos: [t, 0.5, -t * 1.7 + sin * 8.],
            sin,
            cos,
        };
        assert_eq!(
            grid.blocked(&scene, &c),
            scene.objects.iter().any(|o| c.hits(o))
        )
    }
}
#[test]
fn car_length_and_side_differ() {
    let c = Car {
        pos: [0., 0.5, 0.],
        sin: 0.,
        cos: 1.,
    };
    assert!(c.overlaps([0., 0., 1.8], [0.2; 3], 0.));
    assert!(!c.overlaps([1.8, 0., 0.], [0.2; 3], 0.));
}

impl Scene {
    /// Cast a segment against yaw-oriented collision boxes padded in local space.
    /// Radius zero gives a ray segment. Starting inside a box permits escape.
    pub fn cast_boxes(
        &self,
        start: [f64; 3],
        delta: [f64; 3],
        radius: f64,
        ignore: Option<u32>,
    ) -> Option<(u32, f64)> {
        if !radius.is_finite()
            || radius < 0.
            || start.into_iter().chain(delta).any(|x| !x.is_finite())
        {
            return None;
        }
        self.objects
            .iter()
            .filter(|o| {
                o.surface.collision && o.behavior != Behavior::Pickup && Some(o.id) != ignore
            })
            .filter_map(|o| {
                let (s, c) = o.rotation.to_radians().sin_cos();
                let rotate = |[x, y, z]: [f64; 3]| [x * c + z * s, y, z * c - x * s];
                let p = rotate(std::array::from_fn(|i| start[i] - o.position[i]));
                let d = rotate(delta);
                let size = o.collision_size();
                let (mut lo, mut hi) = (f64::NEG_INFINITY, 1f64);
                for k in 0..3 {
                    let h = size[k] * 0.5 + radius;
                    if d[k].abs() < 1e-12 {
                        if p[k].abs() > h {
                            return None;
                        }
                        continue;
                    }
                    let a = (-h - p[k]) / d[k];
                    let b = (h - p[k]) / d[k];
                    lo = lo.max(a.min(b));
                    hi = hi.min(a.max(b));
                    if lo > hi {
                        return None;
                    }
                }
                (lo >= 0.).then_some((o.id, lo))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}
#[test]
fn cast_thin_rotated_boxes() {
    let mut s = Scene::default();
    s.objects.truncate(1);
    let o = &mut s.objects[0];
    o.position = [0.; 3];
    o.scale = [4., 2., 0.02];
    o.rotation = 90.;
    let ray = |s: &Scene, r| {
        s.cast_boxes([-5., 0., 0.], [100., 0., 0.], r, None)
            .unwrap()
            .1
    };
    assert!((ray(&s, 0.) - 0.0499).abs() < 1e-8);
    assert!(ray(&s, 0.2) < ray(&s, 0.));
    assert!(s.cast_boxes([0.; 3], [100., 0., 0.], 0., None).is_none());
    assert!(
        s.cast_boxes([-5., 0., 0.], [100., 0., 0.], 0., Some(s.objects[0].id))
            .is_none()
    );
}
