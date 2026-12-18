//! Two light-space depth maps for the built-in directional light.
//! Coordinates are relative to the camera target, including at large offsets.
use super::{CUBE, Camera, Data, Frame, Library, SPHERE, Scene, shade};
const N: usize = 256;
const SCALE: [f32; 2] = [8., 2.];
#[derive(Default)]
pub(super) struct Maps {
    dir: [f32; 3],
    depth: Vec<(f32, u32)>,
}
fn project([x, y, z]: [f32; 3], k: f32, dir: [f32; 3]) -> [f32; 3] {
    [
        (x - y * (dir[0] / dir[1])) * k + 128.,
        (z - y * (dir[2] / dir[1])) * k + 128.,
        y,
    ]
}
impl Maps {
    pub(super) fn bytes(&self) -> usize {
        self.depth.capacity() * size_of::<(f32, u32)>()
    }
    pub(super) fn build(
        &mut self,
        scene: &Scene,
        lib: &Library,
        origin: [f64; 3],
        editor: bool,
    ) -> bool {
        self.dir = crate::lighting::Sun::at(scene.game.hour).dir;
        self.depth.clear();
        if !scene.game.sun_shadows {
            return true;
        }
        self.depth.resize(2 * N * N, (f32::NEG_INFINITY, 0));
        let mut budget = 8_000_000usize;
        let mut tris = 0usize;
        for (i, o) in scene.objects.iter().enumerate() {
            if editor && o.surface.hidden {
                continue;
            }
            let mesh = if o.surface.pbr.is_some_and(|p| p.sphere) {
                &*SPHERE
            } else if let Some(Data::Model(m)) = o.asset.as_ref().and_then(|id| lib.get(id)) {
                m
            } else {
                &*CUBE
            };
            let offset: [f32; 3] = std::array::from_fn(|j| (o.position[j] - origin[j]) as f32);
            let [w, h, d] = o.scale.map(|v| v as f32);
            let (s, c) = (o.rotation as f32).to_radians().sin_cos();
            let [(a, b), (e, f)] = o.tilt.map(|t| (t as f32).to_radians().sin_cos());
            tris += mesh.tris.len();
            if tris > 250_000 {
                self.depth.clear();
                return false;
            }
            for tri in &mesh.tris {
                let world = tri.map(|[x, y, z, _, _]| {
                    let (x, y, z) = (x * w, y * h, z * d);
                    let (y, z) = (b * y - a * z, a * y + b * z);
                    let (x, y) = (f * x - e * y, e * x + f * y);
                    [
                        offset[0] + x * c - z * s,
                        offset[1] + y,
                        offset[2] + z * c + x * s,
                    ]
                });
                for (level, k) in SCALE.iter().enumerate() {
                    let [p, q, r] = world.map(|v| project(v, *k, self.dir));
                    let bounds = |j: usize| {
                        (p[j].min(q[j]).min(r[j]) as usize)
                            ..(p[j].max(q[j]).max(r[j]).ceil() as usize).min(N)
                    };
                    let xs = bounds(0);
                    let ys = bounds(1);
                    if xs.is_empty() || ys.is_empty() {
                        continue;
                    }
                    let (u, v, t, l) = (q[0] - p[0], q[1] - p[1], r[0] - p[0], r[1] - p[1]);
                    let det = u * l - t * v;
                    if det.abs() < 1e-6 {
                        continue;
                    }
                    let cost = xs.len() * ys.len();
                    if cost > budget {
                        self.depth.clear();
                        return false;
                    }
                    budget -= cost;
                    for y in ys {
                        let dy = y as f32 + 0.5 - p[1];
                        for x in xs.clone() {
                            let dx = x as f32 + 0.5 - p[0];
                            let m = (dx * l - dy * t) / det;
                            let n = (dy * u - dx * v) / det;
                            if m < 0. || n < 0. || m + n > 1. {
                                continue;
                            }
                            let height = p[2] + m * (q[2] - p[2]) + n * (r[2] - p[2]);
                            let slot = &mut self.depth[(level * N + y) * N + x];
                            if height > slot.0 {
                                *slot = (height, i as u32 + 1);
                            }
                        }
                    }
                }
            }
        }
        true
    }
    fn sample(&self, pos: [f32; 3], id: u32, level: usize) -> (f32, f32) {
        let [x, y, z] = project(pos, SCALE[level], self.dir);
        let edge = x.min(y).min(256. - x).min(256. - y);
        if edge < 1. {
            return (1., 0.);
        }
        let (i, j) = ((x - 0.5) as usize, (y - 0.5) as usize);
        let (a, b) = (x - 0.5 - i as f32, y - 0.5 - j as f32);
        let base = (level * N + j) * N + i;
        let test = |at: usize| {
            let (h, owner) = self.depth[at];
            if owner != id && h > z + 0.025 { 0. } else { 1. }
        };
        let row = |at| test(at) * (1. - a) + test(at + 1) * a;
        (
            row(base) * (1. - b) + row(base + N) * b,
            ((edge - 1.) / 12.).min(1.),
        )
    }
    pub(super) fn visibility(&self, pos: [f32; 3], id: u32) -> f32 {
        if self.depth.is_empty() {
            return 1.;
        }
        let (near, w) = self.sample(pos, id, 0);
        if w >= 1. {
            return near;
        }
        let (far, v) = self.sample(pos, id, 1);
        near * w + (1. - w) * (1. - v + far * v)
    }
}
impl Frame {
    pub(super) fn shade_floor(&mut self, cam: &Camera) {
        let (p, q) = cam.tilt;
        for y in 0..self.h {
            let sy = (y as f32 + 0.5 - self.h as f32 * 0.5) / cam.k;
            let denom = p + q * sy * cam.inv;
            if denom <= 0.00001 {
                continue;
            }
            let z = (q * sy - cam.origin[1] as f32) / denom;
            let span = 1. - z * cam.inv;
            if span < 0.08 {
                continue;
            }
            let forward = q * z + p * sy * span;
            let step = span / cam.k;
            for x in 0..self.w {
                if self.ids[y * self.w + x] != 0 {
                    continue;
                }
                let right = (x as f32 + 0.5 - self.w as f32 * 0.5) * step;
                let pos = [
                    right * cam.c - forward * cam.s,
                    -(cam.origin[1] as f32),
                    right * cam.s + forward * cam.c,
                ];
                let v = self.shadows.visibility(pos, 0);
                if v < 1. {
                    let index = y * self.w + x;
                    self.rgb[index] = shade(self.rgb[index], (150. + 105. * v) as u32);
                }
            }
        }
    }
}
#[test]
fn moving_occluder_and_cascade_blend() {
    let mut s = Scene::default();
    s.game.sun_shadows = true;
    s.objects.truncate(1);
    let mut maps = Maps::default();
    let lib = Library::default();
    for x in [0., 14.5, 15., 16., 30., 50.] {
        s.objects[0].position = [x - 2. * 0.46 / 0.82, 2., 2. * 0.33 / 0.82];
        s.objects[0].scale = [4., 1., 4.];
        assert!(maps.build(&s, &lib, [0.; 3], false));
        assert!(maps.visibility([x as f32, 0., 0.], 0) < 0.001);
        assert_eq!(maps.visibility([x as f32, 0., 0.], 1), 1.);
        if x > 10. {
            assert_eq!(maps.visibility([0.; 3], 0), 1.);
        }
    }
    s.objects[0].surface.hidden = true;
    maps.build(&s, &lib, [0.; 3], true);
    assert_eq!(maps.visibility([50., 0., 0.], 0), 1.);
}

#[test]
fn overflow_discards_partial_maps() {
    let mut s = Scene::default();
    s.game.sun_shadows = true;
    let mut o = s.objects[0].clone();
    o.position = [0., 1., 0.];
    o.scale = [200., 2., 200.];
    s.objects = (1..=64)
        .map(|id| {
            o.id = id;
            o.clone()
        })
        .collect();
    let mut maps = Maps::default();
    assert!(!maps.build(&s, &Library::default(), [0.; 3], false));
    assert!(maps.depth.is_empty());
    assert_eq!(maps.visibility([0.; 3], 0), 1.);
}
