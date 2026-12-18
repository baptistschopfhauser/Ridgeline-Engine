//! CPU ray queries for small scenes. Geometry is relative to the first
//! visible object to retain precision when the scene origin is far away.
use super::{CUBE, Data, Library, SPHERE, Scene, Texture};
use crate::lighting::{Kind, Lamp, Sun, dot, rgb, unit};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};
type V = [f32; 3];
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] * b[i])
}
fn scale(a: V, k: f32) -> V {
    a.map(|x| x * k)
}
fn cross([a, b, c]: V, [x, y, z]: V) -> V {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
fn relative(p: [f64; 3], base: [f64; 3]) -> V {
    std::array::from_fn(|i| (p[i] - base[i]) as f32)
}
#[derive(Clone, Copy)]
struct Face {
    center: Option<V>,
    a: V,
    u: V,
    v: V,
    n: V,
    color: V,
    emission: f32,
    metal: f32,
    rough: f32,
    id: u32,
}
impl Face {
    fn normal(&self, p: V, d: V) -> V {
        let n = self.center.map_or(self.n, |c| unit(sub(p, c)));
        if dot(d, n) > 0. { scale(n, -1.) } else { n }
    }
    fn hit(&self, p: V, d: V) -> Option<f32> {
        let h = cross(d, self.v);
        let det = dot(self.u, h);
        if det.abs() < 1e-9 {
            return None;
        }
        let s = sub(p, self.a);
        let u = dot(s, h) / det;
        if !(0.0..=1.).contains(&u) {
            return None;
        }
        let q = cross(s, self.u);
        let v = dot(d, q) / det;
        if v < 0. || u + v > 1. {
            return None;
        }
        let t = dot(self.v, q) / det;
        (t > 0.0002).then_some(t)
    }
}
struct Node {
    lo: V,
    hi: V,
    first: usize,
    end: usize,
    skip: usize,
}
impl Node {
    fn build(nodes: &mut Vec<Self>, faces: &mut [Face], first: usize) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for f in faces.iter() {
            for p in [f.a, add(f.a, f.u), add(f.a, f.v)] {
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i] - 0.0001);
                    hi[i] = hi[i].max(p[i] + 0.0001);
                }
            }
        }
        let at = nodes.len();
        let leaf = faces.len() <= 6;
        nodes.push(Node {
            lo,
            hi,
            first,
            end: if leaf { first + faces.len() } else { first },
            skip: 0,
        });
        if !leaf {
            let axis = (0..3)
                .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
                .unwrap();
            let mid = faces.len() / 2;
            let center = |f: &Face| 3. * f.a[axis] + f.u[axis] + f.v[axis];
            faces.select_nth_unstable_by(mid, |a, b| center(a).total_cmp(&center(b)));
            let (l, r) = faces.split_at_mut(mid);
            Self::build(nodes, l, first);
            Self::build(nodes, r, first + mid);
        }
        nodes[at].skip = nodes.len();
    }
    fn intersects(&self, p: V, inv: V, mut far: f32) -> bool {
        let mut near = 0f32;
        for i in 0..3 {
            let a = (self.lo[i] - p[i]) * inv[i];
            let b = (self.hi[i] - p[i]) * inv[i];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        near <= far
    }
}
/// An immutable snapshot shared by ray queries and the probe integrator.
pub struct World {
    faces: Vec<Face>,
    nodes: Vec<Node>,
    lamps: Vec<(u32, Lamp)>,
    sun: Sun,
    cast: bool,
    base: [f64; 3],
}
impl World {
    pub fn build(scene: &Scene, lib: &Library, editor: bool) -> Result<Self, String> {
        let mut faces = Vec::new();
        let mut lamps = vec![];
        let mut graphs = std::collections::HashMap::new();
        let base = scene
            .objects
            .iter()
            .find(|o| !editor || !o.surface.hidden)
            .ok_or("GI needs visible scene objects")?
            .position;
        for o in scene
            .objects
            .iter()
            .filter(|o| !editor || !o.surface.hidden)
        {
            let m = o.surface.pbr.unwrap_or_default();
            if let Some(l) = Lamp::from(o, base) {
                lamps.push((o.id, l))
            }
            let mesh = if m.sphere {
                &*SPHERE
            } else if let Some(id) = &o.asset {
                match lib.get(id) {
                    Some(Data::Model(mesh)) => mesh,
                    _ => return Err(format!("Missing mesh on {}", o.name)),
                }
            } else {
                &*CUBE
            };
            if faces.len() + mesh.tris.len() > 100_000 {
                return Err("Ray budget exceeded (100k triangles)".into());
            }
            let map = if let Some(g) = &o.surface.graph {
                if !graphs.contains_key(g) {
                    graphs.insert(g, g.bake()?);
                }
                graphs.get(g)
            } else if let Some(id) = &o.texture {
                match lib.get(id) {
                    Some(Data::Image(t)) => Some(t),
                    _ => return Err(format!("Missing texture on {}", o.name)),
                }
            } else {
                mesh.embedded.as_ref()
            };
            let axes = o.axes();
            let center = relative(o.position, base);
            for tri in &mesh.tris {
                let [a, b, c] = tri.map(|v| -> V {
                    std::array::from_fn(|i| {
                        center[i]
                            + (0..3)
                                .map(|j| axes[j][i] * o.scale[j] * v[j] as f64)
                                .sum::<f64>() as f32
                    })
                });
                let u = sub(b, a);
                let v = sub(c, a);
                let n = unit(cross(u, v));
                if dot(n, n) < 0.99 {
                    continue;
                }
                let mut color =
                    rgb(o
                        .surface
                        .tint
                        .unwrap_or(if map.is_some() { 0xffffff } else { 0x97b1cb }));
                if let Some(tex) = map {
                    let ix = |k: usize, n: usize| {
                        let t = tri.iter().map(|p| p[k + 3]).sum::<f32>() * o.surface.uv[k] / 3.;
                        let t = if m.clamp {
                            t.clamp(0., 1.)
                        } else {
                            t.rem_euclid(1.)
                        };
                        ((t * n as f32) as usize).min(n - 1)
                    };
                    let pixel = tex.rgb[(tex.h - 1 - ix(1, tex.h)) * tex.w + ix(0, tex.w)];
                    if pixel >> 24 < 128 && !m.opaque {
                        continue;
                    }
                    color = mul(color, rgb(pixel));
                }
                faces.push(Face {
                    center: (m.sphere
                        && (o.scale[0] - o.scale[1]).abs() < 1e-6
                        && (o.scale[0] - o.scale[2]).abs() < 1e-6)
                        .then_some(center),
                    a,
                    u,
                    v,
                    n,
                    color,
                    emission: m.emission,
                    metal: m.metallic,
                    rough: m.roughness,
                    id: o.id,
                });
            }
        }
        if faces.is_empty() {
            return Err("No ray-visible faces".into());
        }
        let mut nodes = vec![];
        Node::build(&mut nodes, &mut faces, 0);
        Ok(Self {
            faces,
            nodes,
            lamps,
            base,
            sun: Sun::at(scene.game.hour),
            cast: scene.game.sun_shadows,
        })
    }
    pub fn triangles(&self) -> usize {
        self.faces.len()
    }
    fn hit(&self, p: V, d: V, mut far: f32, ignore: u32) -> Option<(f32, &Face)> {
        let inv = d.map(|x| {
            if x.abs() < 1e-16 {
                1e16f32.copysign(x)
            } else {
                x.recip()
            }
        });
        let mut at = 0;
        let mut best = None;
        while at < self.nodes.len() {
            let node = &self.nodes[at];
            if !node.intersects(p, inv, far) {
                at = node.skip;
                continue;
            }
            for f in &self.faces[node.first..node.end] {
                if f.id != ignore
                    && let Some(t) = f.hit(p, d)
                    && t < far
                {
                    far = t;
                    best = Some((t, f));
                }
            }
            at += 1;
        }
        best
    }
    fn direct(&self, p: V, n: V, seed: &mut u32) -> V {
        self.direct_sample(p, n, seed, [0.; 2])
    }
    fn direct_sample(&self, p: V, n: V, seed: &mut u32, cell: [f32; 2]) -> V {
        let mut result = [0.; 3];
        let skip_sun = *seed == 0 && !self.cast;
        let mut light = |d: V, power: V, max: f32, id: u32| {
            let cos = dot(n, d);
            if cos > 0. && ((id == 0 && skip_sun) || self.hit(p, d, max, id).is_none()) {
                result = add(result, scale(power, cos / PI))
            }
        };
        light(self.sun.dir, self.sun.power, f32::INFINITY, 0);
        for &(id, l) in &self.lamps {
            if l.kind == Kind::Sun {
                light(scale(l.dir, -1.), l.color, f32::INFINITY, id);
                continue;
            }
            let mut delta = sub(l.p, p);
            if l.kind == Kind::Area {
                let [a, b] = if *seed != 0 {
                    [rand(seed) * 2. - 1., rand(seed) * 2. - 1.]
                } else {
                    cell
                };
                delta[0] += l.radius * a;
                delta[2] += l.radius * b;
            }
            let dist = dot(delta, delta).sqrt();
            let d = unit(delta);
            let angle = -dot(l.dir, d);
            let weight = match l.kind {
                Kind::Spot => ((angle - 0.78) / 0.15).clamp(0., 1.),
                Kind::Area => angle.max(0.),
                _ => 1.,
            };
            light(d, scale(l.color, weight / (dist * dist).max(0.1)), dist, id);
        }
        result
    }
    fn trace(&self, mut p: V, mut d: V, seed: &mut u32, bounces: usize) -> V {
        let mut throughput = [1.; 3];
        let mut result = [0.; 3];
        for _ in 0..bounces {
            let Some((t, f)) = self.hit(p, d, f32::INFINITY, 0) else {
                return add(result, mul(throughput, self.sun.radiance(d)));
            };
            p = add(p, scale(d, t));
            let n = f.normal(p, d);
            p = add(p, scale(n, 0.001));
            let light = add(
                [f.emission; 3],
                scale(self.direct(p, n, seed), 1. - f.metal),
            );
            throughput = mul(throughput, f.color);
            result = add(result, mul(throughput, light));
            let diffuse = cosine(n, seed);
            if rand(seed) < f.metal {
                let reflected = sub(d, scale(n, 2. * dot(n, d)));
                let a = f.rough * f.rough;
                d = unit(add(scale(reflected, 1. - a), scale(diffuse, a)));
            } else {
                d = diffuse
            }
        }
        result
    }
}
fn rand(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed >> 8) as f32 / 16777216.
}
fn cosine(n: V, seed: &mut u32) -> V {
    let x = unit(cross(
        n,
        if n[1].abs() < 0.9 {
            [0., 1., 0.]
        } else {
            [1., 0., 0.]
        },
    ));
    let y = cross(n, x);
    let (s, c) = (rand(seed) * TAU).sin_cos();
    let u = rand(seed);
    add(
        scale(n, (1. - u).sqrt()),
        scale(add(scale(x, c), scale(y, s)), u.sqrt()),
    )
}

#[path = "reflections.rs"]
mod reflections;
pub(super) use reflections::Capture;
type Captures = std::sync::Arc<std::collections::BTreeMap<u32, Capture>>;
// L0 and L1 real spherical harmonics with cosine convolution folded in.
// For a uniform sphere sample, irradiance/pi = mean(L) + 2 n.dot(mean(L w)).
type Coeff = [[f32; 3]; 4];
const D: [usize; 3] = [6, 4, 6];
const COUNT: usize = D[0] * D[1] * D[2];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Volume {
    base: [f64; 3],
    min: V,
    step: V,
    sh: Vec<Coeff>,
    maps: Maps,
    #[serde(default)]
    reflections: Captures,
}
impl Volume {
    pub fn valid(&self) -> bool {
        self.reflections.len() <= reflections::LIMIT
            && self.reflections.values().all(Capture::valid)
            && self.maps.len() <= 12
            && self.maps.values().all(Atlas::valid)
            && self.sh.len() == COUNT
            && self.base.iter().all(|x| x.abs() <= 1e9)
            && self.min.iter().all(|x| x.abs() <= 1e5)
            && self.step.iter().all(|x| (0.00001..=1e5).contains(x))
            && self.sh.iter().flatten().flatten().all(|x| x.abs() <= 1e7)
    }
    fn sample(&self, p: V, n: V) -> V {
        let mut index = 0;
        let mut w = [[0.; 2]; 3];
        for (i, stride) in [1, D[0], D[0] * D[1]].into_iter().enumerate() {
            let v = ((p[i] - self.min[i]) / self.step[i]).clamp(0., (D[i] - 1) as f32);
            let j = (v as usize).min(D[i] - 2);
            index += j * stride;
            let u = v - j as f32;
            w[i] = [1. - u, u];
        }
        let mut value = [0.; 3];
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    let c = &self.sh[index + x + D[0] * (y + D[1] * z)];
                    let weight = w[0][x] * w[1][y] * w[2][z];
                    for i in 0..3 {
                        value[i] +=
                            weight * (c[0][i] + c[1][i] * n[0] + c[2][i] * n[1] + c[3][i] * n[2]);
                    }
                }
            }
        }
        value.map(|x| x.max(0.))
    }
}
impl World {
    fn probes(&self, count: usize) -> Result<Volume, String> {
        let root = &self.nodes[0];
        let extent = sub(root.hi, root.lo);
        if extent.iter().any(|&v| v > 10000.) {
            return Err("Use a smaller area for GI".into());
        }
        let min = std::array::from_fn(|i| root.lo[i] + extent[i] * 0.07);
        let step = std::array::from_fn(|i| (extent[i] * 0.86 / (D[i] - 1) as f32).max(0.001));
        let mut sh = vec![[[0.; 3]; 4]; COUNT];
        for (idx, c) in sh.iter_mut().enumerate() {
            let grid = [idx % D[0], idx / D[0] % D[1], idx / (D[0] * D[1])];
            let p = add(min, mul(step, grid.map(|i| i as f32)));
            let mut seed = (idx as u32 + 1).wrapping_mul(2654435761);
            let start = rand(&mut seed) * TAU;
            for j in 0..count {
                let y = 1. - 2. * (j as f32 + 0.5) / count as f32;
                let r = (1. - y * y).sqrt();
                let (s, a) = (start + j as f32 * 2.3999631).sin_cos();
                let d = [r * a, y, r * s];
                let radiance = self
                    .trace(p, d, &mut seed, 2)
                    .map(|x| x.min(20.) / count as f32);
                c[0] = add(c[0], radiance);
                for i in 0..3 {
                    c[i + 1] = add(c[i + 1], scale(radiance, 2. * d[i]));
                }
            }
        }
        let v = Volume {
            base: self.base,
            min,
            step,
            sh,
            maps: Default::default(),
            reflections: Default::default(),
        };
        if !v.valid() {
            return Err("Invalid irradiance volume".into());
        }
        Ok(v)
    }
}
pub fn bake(scene: &Scene, lib: &Library) -> Result<Volume, String> {
    World::build(scene, lib, true)?.solve(scene, true, 192)
}
fn key(scene: &Scene, lib: &Library, editor: bool) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    scene.game.hour.hash(&mut hash);
    scene.game.sun_shadows.hash(&mut hash);
    lib.signature.hash(&mut hash);
    for o in scene
        .objects
        .iter()
        .filter(|o| !editor || !o.surface.hidden)
    {
        o.id.hash(&mut hash);
        for x in o
            .position
            .into_iter()
            .chain(o.scale)
            .chain(o.tilt)
            .chain([o.rotation])
        {
            x.to_bits().hash(&mut hash)
        }
        o.asset.hash(&mut hash);
        o.texture.hash(&mut hash);
        o.surface.tint.hash(&mut hash);
        o.surface.graph.hash(&mut hash);
        o.surface.uv.map(f32::to_bits).hash(&mut hash);
        let m = o.surface.pbr.unwrap_or_default();
        [m.power, m.emission, m.roughness, m.metallic]
            .map(f32::to_bits)
            .hash(&mut hash);
        (m.light as u8, m.kelvin, m.sphere, m.opaque, m.clamp).hash(&mut hash);
        // Changing receiver eligibility must also invalidate live captures.
        (
            m.coat,
            matte(o),
            o.behavior == crate::runtime::Behavior::Static,
        )
            .hash(&mut hash);
    }
    hash.finish()
}
type Task = std::thread::JoinHandle<Result<(Volume, f32), String>>;
#[derive(Default)]
pub struct Cache {
    active: Option<Volume>,
    offset: V,
    last: Option<u64>,
    job: Option<Task>,
    pub error: Option<String>,
    pub ms: f32,
}
impl Cache {
    pub(super) fn captures(&self) -> Option<Captures> {
        self.active.as_ref().map(|v| v.reflections.clone())
    }
    pub fn reflection_count(&self) -> usize {
        self.active.as_ref().map_or(0, |v| v.reflections.len())
    }
    pub(super) fn maps(&self) -> Option<Maps> {
        self.active.as_ref().map(|v| v.maps.clone())
    }
    pub fn pending(&self) -> bool {
        self.job.is_some()
    }
    pub fn ready(&self) -> bool {
        self.active.is_some()
    }
    pub fn bytes(&self) -> usize {
        self.active.as_ref().map_or(0, |v| {
            v.sh.capacity() * size_of::<Coeff>()
                + v.reflections.values().map(Capture::bytes).sum::<usize>()
                + v.maps
                    .values()
                    .map(|m| m.tex.rgb.capacity() * 4)
                    .sum::<usize>()
        })
    }
    pub(super) fn update(&mut self, scene: &Scene, lib: &Library, origin: [f64; 3], editor: bool) {
        if !scene.game.live_gi {
            self.last = None;
            self.ms = 0.;
            self.error = None;
            if self.job.as_ref().is_some_and(|j| j.is_finished()) {
                self.job.take();
            }
            let same = match (&self.active, &scene.irradiance) {
                (Some(a), Some(b)) => {
                    std::sync::Arc::ptr_eq(&a.maps, &b.maps)
                        && std::sync::Arc::ptr_eq(&a.reflections, &b.reflections)
                        && a.sh == b.sh
                        && a.base == b.base
                        && a.min == b.min
                        && a.step == b.step
                }
                (None, None) => true,
                _ => false,
            };
            if !same {
                self.active = scene.irradiance.clone().filter(Volume::valid);
            }
        } else {
            if self.job.as_ref().is_some_and(|j| j.is_finished()) {
                let result = self
                    .job
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err("GI worker stopped".into()));
                if self.last.is_some() {
                    match result {
                        Ok((v, ms)) => {
                            self.active = Some(v);
                            self.ms = ms;
                            self.error = None
                        }
                        Err(e) => {
                            self.error = Some(e);
                            self.active = None
                        }
                    }
                }
            }
            if self.job.is_none() {
                let next = key(scene, lib, editor);
                if self.last != Some(next) {
                    if self.last.is_none() {
                        self.active = None
                    }
                    self.last = Some(next);
                    let s = scene.clone();
                    let lib = lib.clone();
                    match std::thread::Builder::new()
                        .name("ridgeline-probes".into())
                        .spawn(move || {
                            let t = std::time::Instant::now();
                            let volume = World::build(&s, &lib, editor)?.solve(&s, editor, 48)?;
                            Ok((volume, t.elapsed().as_secs_f32() * 1000.))
                        }) {
                        Ok(j) => self.job = Some(j),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
        }
        if let Some(v) = &self.active {
            self.offset = relative(origin, v.base);
        }
    }
    pub(super) fn sample(&self, p: V, n: V) -> Option<V> {
        self.active
            .as_ref()
            .map(|v| v.sample(add(self.offset, p), n))
    }
}

/// Same perspective lens and target convention as the viewport.
#[derive(Clone, Copy)]
pub struct View {
    pub target: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
    pub ev: f32,
}
impl World {
    pub fn path_png(
        &self,
        view: View,
        size: (usize, usize),
        samples: u32,
    ) -> Result<Vec<u8>, String> {
        let (w, h) = size;
        if w == 0
            || h == 0
            || w > 2048
            || h > 2048
            || !(1..=256).contains(&samples)
            || !view.distance.is_finite()
            || view.distance <= 0.
        {
            return Err("Invalid render dimensions or camera".into());
        }
        let (s, c) = (view.yaw as f32).sin_cos();
        let (p, q) = (view.pitch as f32).sin_cos();
        let forward = [s * q, -p, -c * q];
        let right = [c, 0., s];
        let up = [s * p, q, -c * p];
        let eye = sub(
            relative(view.target, self.base),
            scale(forward, view.distance as f32),
        );
        let mut pixels = vec![Sample::default(); w * h];
        let pixel = 1. / (1.25 * h as f32);
        let gain = view.ev.exp2() / samples as f32;
        let threads = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(8);
        let stride = pixels.len().div_ceil(threads);
        std::thread::scope(|scope| {
            for (j, chunk) in pixels.chunks_mut(stride).enumerate() {
                scope.spawn(move || {
                    for (i, color) in chunk.iter_mut().enumerate() {
                        let at = j * stride + i;
                        let mut seed = (at as u32 + 1).wrapping_mul(2654435761);
                        let mut sum = [0.; 3];
                        for _ in 0..samples {
                            let x = (at % w) as f32 + rand(&mut seed) - 0.5 * w as f32;
                            let y = 0.5 * h as f32 - (at / w) as f32 - rand(&mut seed);
                            let d = unit(add(
                                forward,
                                scale(add(scale(right, x), scale(up, y)), pixel),
                            ));
                            sum = add(sum, self.trace(eye, d, &mut seed, 4));
                        }
                        let x = (at % w) as f32 + 0.5 - 0.5 * w as f32;
                        let y = 0.5 * h as f32 - (at / w) as f32 - 0.5;
                        let d = unit(add(
                            forward,
                            scale(add(scale(right, x), scale(up, y)), pixel),
                        ));
                        if let Some((depth, f)) = self.hit(eye, d, f32::INFINITY, 0) {
                            color.depth = depth;
                            color.id = f.id;
                            color.normal = f.normal(add(eye, scale(d, depth)), d);
                        }
                        color.rgb = scale(sum, gain);
                    }
                });
            }
        });
        denoise(&mut pixels, w, h);
        crate::starter::image_png(w, h, |x, y| pixels[x + y * w].rgb.map(film))
            .map_err(|e| e.to_string())
    }
}
fn film(x: f32) -> u8 {
    let t = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0., 1.);
    let srgb = if t <= 0.0031308 {
        12.92 * t
    } else {
        1.055 * t.powf(1. / 2.4) - 0.055
    };
    (srgb * 255.).round() as u8
}
#[derive(Clone, Copy, Default)]
struct Sample {
    rgb: V,
    normal: V,
    depth: f32,
    id: u32,
}
// Sparse multi-scale bilateral filter in linear light. Reject surfaces
// across silhouettes and downweight depth, color and normal discontinuities.
fn denoise(pixels: &mut [Sample], w: usize, h: usize) {
    let mut next = vec![[0.; 3]; pixels.len()];
    for step in [1isize, 2, 4] {
        for (i, p) in pixels.iter().enumerate() {
            let mut sum = p.rgb;
            let mut total = 1.;
            if p.id != 0 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let x = (i % w) as isize + dx * step;
                        let y = (i / w) as isize + dy * step;
                        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
                            continue;
                        }
                        let q = &pixels[y as usize * w + x as usize];
                        if p.id != q.id {
                            continue;
                        }
                        let dn = 1. - dot(p.normal, q.normal).clamp(0., 1.);
                        let dz = (p.depth - q.depth).abs() * h as f32
                            / (step as f32 * p.depth.max(0.001));
                        let diff = sub(p.rgb, q.rgb);
                        let dc = dot(diff, diff) / (0.02 + dot(p.rgb, p.rgb) + dot(q.rgb, q.rgb));
                        let weight = if dx * dy == 0 { 0.65 } else { 0.42 }
                            * (-36. * dn - 0.22 * dz - 1.6 * step as f32 * dc).exp();
                        sum = add(sum, scale(q.rgb, weight));
                        total += weight;
                    }
                }
            }
            next[i] = scale(sum, 1. / total);
        }
        for (p, c) in pixels.iter_mut().zip(&next) {
            p.rgb = *c
        }
    }
}

// Six contiguous charts per box. Store incident diffuse light divided by pi,
// independent of albedo and exposure. Linear values 0..4 use sRGB encoding.
pub(super) type Maps = std::sync::Arc<std::collections::BTreeMap<u32, Atlas>>;
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Atlas {
    position: [f64; 3],
    scale: [f64; 3],
    tilt: [f64; 2],
    yaw: f64,
    pub tex: crate::assets::Texture,
}
fn matte(o: &crate::Object) -> bool {
    let m = o.surface.pbr.unwrap_or_default();
    o.asset.is_none()
        && o.texture.is_none()
        && o.surface.graph.is_none()
        && o.surface.normal.is_none()
        && !m.sphere
        && !m.transmission
        && !m.scatter
        && !m.coat
        && !m.anisotropic
        && m.metallic == 0.
        && m.roughness >= 0.65
        && m.emission == 0.
        && o.behavior == crate::runtime::Behavior::Static
}
impl Atlas {
    fn valid(&self) -> bool {
        matches!(self.tex.h, 32 | 64)
            && self.tex.w == 6 * self.tex.h
            && self.tex.rgb.len() == self.tex.w * self.tex.h
            && self
                .position
                .into_iter()
                .chain(self.scale)
                .chain(self.tilt)
                .chain([self.yaw])
                .all(f64::is_finite)
    }
    pub(super) fn applies(&self, o: &crate::Object) -> bool {
        matte(o)
            && self.position == o.position
            && self.scale == o.scale
            && self.tilt == o.tilt
            && self.yaw == o.rotation
    }
}
/// Bilinear filtering of the six horizontal lightmap charts. Clamp each
/// footprint to its own face before reading the four neighbours. The fixed
/// point weights and rounding are shared with the D3D11 tile shader.
#[inline]
pub(super) fn filtered(tex: &Texture, u: f32, v: f32) -> u32 {
    // Texel coordinates are nonnegative and fit in 24.8 fixed point.
    let side = tex.h as u32;
    let left = ((u * 6.) as u32).min(5) * side;
    let x = ((u * (tex.w * 256) as f32 - 127.5) as u32).clamp(left << 8, (left + side - 1) << 8);
    let y = (((1. - v) * (side * 256) as f32 - 127.5) as u32).min((side - 1) << 8);
    let i = (x >> 8).min(left + side - 2);
    let j = (y >> 8).min(side - 2);
    let fx = x - (i << 8);
    let fy = y - (j << 8);
    let at = j as usize * tex.w + i as usize;
    let mix = |a: u32, b: u32, t: u32| {
        let pair = |a: u32, b: u32| {
            (((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t + 0x800080) >> 8) & 0xff00ff
        };
        pair(a, b) | ((pair(a >> 8, b >> 8) & 255) << 8)
    };
    let row = |p: usize| mix(tex.rgb[p], tex.rgb[p + 1], fx);
    mix(row(at), row(at + tex.w), fy)
}
pub(super) fn box_mesh() -> crate::assets::Mesh {
    let mut tris = CUBE.tris.clone();
    for tri in &mut tris {
        let axis = (0..3)
            .find(|&k| tri[0][k] == tri[1][k] && tri[0][k] == tri[2][k])
            .unwrap();
        let face = 2 * axis + usize::from(tri[0][axis] > 0.);
        for p in tri {
            p[3] = (face as f32 + (p[(axis + 1) % 3] + 0.5).clamp(0.0001, 0.9999)) / 6.;
            p[4] = (p[(axis + 2) % 3] + 0.5).clamp(0.0001, 0.9999);
        }
    }
    crate::assets::Mesh {
        tris,
        size: CUBE.size,
        embedded: None,
    }
}
impl World {
    // Visibility for indirect light only. The direct term already tests
    // shadow rays. Distance weighting avoids darkening the whole room.
    fn local_visibility(&self, p: V, rays: &[V], owner: u32) -> f32 {
        let mut blocked = 0.;
        for &d in rays {
            if let Some((t, _)) = self.hit(p, d, 1.5, owner) {
                blocked += (1. - t / 1.5).powi(2);
            }
        }
        1. - 0.88 * blocked / rays.len() as f32
    }
    fn solve(&self, scene: &Scene, editor: bool, samples: usize) -> Result<Volume, String> {
        let mut volume = self.probes(samples)?;
        let mut maps = std::collections::BTreeMap::new();
        let h = if samples < 100 { 32 } else { 64 };
        let w = 6 * h;
        let encode = |x: f32| {
            let t = (x * 0.25).clamp(0., 1.);
            let s = if t <= 0.0031308 {
                12.92 * t
            } else {
                1.055 * t.powf(1. / 2.4) - 0.055
            };
            (s * 255.).round() as u32
        };
        for o in scene
            .objects
            .iter()
            .filter(|o| (!editor || !o.surface.hidden) && matte(o))
        {
            if maps.len() == 12 {
                break;
            }
            let size = o.scale.map(|x| x as f32);
            if !(0..3).any(|i| size[i] * size[(i + 1) % 3] >= 4.) {
                continue;
            }
            let axes = o.axes().map(|a| a.map(|x| x as f32));
            let center = relative(o.position, self.base);
            let mut pixels = vec![0; w * h];
            for face in 0..6 {
                let k = face / 2;
                let u = (k + 1) % 3;
                let v = (k + 2) % 3;
                let n = scale(axes[k], if face % 2 == 0 { -1. } else { 1. });
                let mid = add(center, scale(n, size[k] * 0.5 + 0.002));
                // Lower sampling density on thin edges.
                let nx = h.min((size[u] * 10.).ceil() as usize).max(1);
                let ny = h.min((size[v] * 10.).ceil() as usize).max(1);
                let count = if samples < 100 { 3 } else { 10 };
                let rays: Vec<_> = (0..count)
                    .map(|j| {
                        let r = ((j as f32 + 0.5) / count as f32).sqrt();
                        let (s, c) = (2.3999631 * j as f32).sin_cos();
                        add(
                            scale(n, (1. - r * r).sqrt()),
                            add(scale(axes[u], r * c), scale(axes[v], r * s)),
                        )
                    })
                    .collect();
                for y in 0..ny {
                    for x in 0..nx {
                        let p = add(
                            add(
                                mid,
                                scale(axes[u], size[u] * ((x as f32 + 0.5) / nx as f32 - 0.5)),
                            ),
                            scale(axes[v], size[v] * ((y as f32 + 0.5) / ny as f32 - 0.5)),
                        );
                        let indirect =
                            scale(volume.sample(p, n), self.local_visibility(p, &rays, o.id));
                        let direct = if samples < 100 {
                            self.direct(p, n, &mut 0)
                        } else {
                            // Stratify the texel and square emitter in different
                            // orders. Avoid noise and correlated area-light rays.
                            let mut sum = [0.; 3];
                            for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                                let dx = scale(axes[u], a * 0.5 * size[u] / nx as f32);
                                let dy = scale(axes[v], b * 0.5 * size[v] / ny as f32);
                                sum = add(
                                    sum,
                                    self.direct_sample(add(p, add(dx, dy)), n, &mut 0, [b, -a]),
                                );
                            }
                            scale(sum, 0.25)
                        };
                        let light = add(indirect, direct);
                        let [r, g, b] = light.map(encode);
                        let c = 0xff000000 | (r << 16) | (g << 8) | b;
                        for row in y * h / ny..(y + 1) * h / ny {
                            let i = (h - row - 1) * w + face * h;
                            pixels[i + x * h / nx..i + (x + 1) * h / nx].fill(c);
                        }
                    }
                }
            }
            maps.insert(
                o.id,
                Atlas {
                    position: o.position,
                    scale: o.scale,
                    tilt: o.tilt,
                    yaw: o.rotation,
                    tex: crate::assets::Texture { w, h, rgb: pixels },
                },
            );
        }
        volume.maps = std::sync::Arc::new(maps);
        volume.reflections = reflections::capture(self, &volume, scene, editor, samples >= 100);
        Ok(volume)
    }
}

/// Keep the display conversion outside the raster loop. A shared source
/// pointer identifies immutable atlas storage, including across undo.
#[derive(Default)]
pub(super) struct DisplayMaps {
    source: Option<Maps>,
    maps: std::collections::BTreeMap<u32, (V, crate::assets::Texture)>,
}
impl DisplayMaps {
    pub fn bytes(&self) -> usize {
        self.maps.values().map(|(_, m)| m.rgb.capacity() * 4).sum()
    }
    pub fn set_source(&mut self, source: Option<Maps>) {
        if !matches!((&self.source,&source),(Some(a),Some(b)) if std::sync::Arc::ptr_eq(a,b)) {
            self.maps.clear();
        }
        self.source = source;
    }
    pub fn get(
        &mut self,
        id: u32,
        data: &crate::assets::Texture,
        gain: V,
    ) -> &crate::assets::Texture {
        let (prev, out) = self.maps.entry(id).or_insert_with(|| {
            (
                [-1.; 3],
                crate::assets::Texture {
                    w: data.w,
                    h: data.h,
                    rgb: Vec::new(),
                },
            )
        });
        if *prev != gain {
            let terms = crate::lighting::Terms {
                mul: gain,
                add: [0.; 3],
                flags: 1,
            };
            let lut: [u32; 256] = std::array::from_fn(|i| terms.evaluate(i as u32 * 0x010101));
            out.rgb.clear();
            out.rgb.extend(data.rgb.iter().map(|&c| {
                0xff000000
                    | (lut[(c >> 16 & 255) as usize] & 0xff0000)
                    | (lut[(c >> 8 & 255) as usize] & 0xff00)
                    | (lut[(c & 255) as usize] & 255)
            }));
            *prev = gain;
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bvh_nearest_and_shadows() {
        let mut s = Scene::default();
        for (i, o) in s.objects.iter_mut().enumerate() {
            o.position = [0., 0., -3. * i as f64];
            o.scale = [2.; 3];
        }
        let w = World::build(&s, &Library::default(), true).unwrap();
        let p = [0., 0., 3.];
        let d = [0., 0., -1.];
        assert!(w.hit(p, d, 1.9, 0).is_none());
        let (distance, face) = w.hit(p, d, 100., 0).unwrap();
        assert!((distance - 2.).abs() < 1e-5);
        assert_eq!(face.id, s.objects[0].id);
        assert!((w.hit(p, d, 100., face.id).unwrap().0 - 5.).abs() < 1e-5);
        assert!(w.hit(p, [1., 0., 0.], 100., 0).is_none());
        assert_eq!(w.local_visibility(p, &[d], 0), 1.);
        assert!(w.local_visibility([0., 0., 1.02], &[d], 0) < 0.2);
        let dir = w.sun.dir;
        assert_eq!(w.direct(scale(dir, -4.), dir, &mut 42), [0.; 3]);
        assert!(w.direct(scale(dir, 4.), dir, &mut 42)[0] > 0.);
    }
    #[test]
    fn sh_interpolation_and_rejection() {
        let mut v = Volume {
            base: [0.; 3],
            min: [0.; 3],
            step: [1.; 3],
            sh: vec![[[0.; 3]; 4]; COUNT],
            maps: Default::default(),
            reflections: Default::default(),
        };
        for (i, c) in v.sh.iter_mut().enumerate() {
            c[0] = [(i % D[0]) as f32, 1., 1.];
            c[2] = [0., 0.75, 0.];
        }
        assert_eq!(v.sample([1.5, 2., 2.], [0., 1., 0.]), [1.5, 1.75, 1.]);
        assert_eq!(v.sample([99.; 3], [0., -1., 0.]), [5., 0.25, 1.]);
        assert!(v.valid());
        v.step[1] = 0.;
        assert!(!v.valid());
        v.step[1] = 1.;
        v.sh.pop();
        assert!(!v.valid());
    }
    #[test]
    fn emission_bleeds_and_light_cache_expires() {
        let mut s = Scene {
            version: 3,
            ..Default::default()
        };
        s.game.live_gi = true;
        for (i, o) in s.objects.iter_mut().enumerate() {
            o.position = [i as f64 * 3., 0., 0.];
            o.scale = [2.; 3];
            o.surface.tint = Some(0xff0000);
        }
        let lib = Library::default();
        let old = key(&s, &lib, true);
        let mut cache = Cache::default();
        let mut refresh = |scene: &Scene| {
            let start = std::time::Instant::now();
            loop {
                cache.update(scene, &lib, [0.; 3], true);
                if !cache.pending() {
                    break;
                }
                assert!(start.elapsed().as_secs() < 15);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            cache.sample([0.; 3], [0., 1., 0.]).unwrap()
        };
        let before = refresh(&s);
        s.objects[0].surface.pbr.get_or_insert_default().emission = 3.;
        assert_ne!(old, key(&s, &lib, true));
        let after = refresh(&s);
        assert!(after[0] > before[0] + 1.);
        assert_eq!(after[1], before[1]);
        cache.update(&s, &lib, [3.; 3], true);
        assert!(!cache.pending());
        s.game.live_gi = false;
        cache.update(&s, &lib, [0.; 3], true);
        assert!(!cache.ready());
    }
    #[test]
    fn filter_preserves_discontinuities() {
        let mut row = vec![
            Sample {
                normal: [0., 1., 0.],
                id: 1,
                depth: 2.,
                rgb: [0.5; 3]
            };
            32
        ];
        row[4].rgb = [0.6; 3];
        for q in &mut row[16..] {
            q.id = 2;
            q.rgb = [1.; 3]
        }
        denoise(&mut row, 32, 1);
        assert!(row[4].rgb[0] < 0.6);
        assert_eq!(row[16].rgb, [1.; 3]);
        assert!(film(0.) == 0 && film(0.5) < film(10.));
    }
}

#[test]
fn atlas_rejection_and_exposure() {
    let mut s = Scene {
        version: 3,
        ..Default::default()
    };
    s.objects.truncate(1);
    s.objects[0].surface.pbr.get_or_insert_default().roughness = 0.8;
    let mut v = World::build(&s, &Library::default(), true)
        .unwrap()
        .solve(&s, true, 8)
        .unwrap();
    let id = s.objects[0].id;
    let map = &v.maps[&id];
    assert!(map.applies(&s.objects[0]));
    let mut cache = DisplayMaps::default();
    cache.set_source(Some(v.maps.clone()));
    let dark = cache.get(id, &map.tex, [0.25; 3]).rgb.clone();
    let bright = cache.get(id, &map.tex, [4.; 3]);
    assert_ne!(dark, bright.rgb);
    s.objects[0].position[0] += 1.;
    assert!(!map.applies(&s.objects[0]));
    cache.set_source(None);
    std::sync::Arc::get_mut(&mut v.maps)
        .unwrap()
        .get_mut(&id)
        .unwrap()
        .tex
        .rgb
        .pop();
    s.irradiance = Some(v);
    assert!(s.validate().is_err());
}

#[test]
fn filter_interpolates_without_crossing_chart_edges() {
    let mut tex = Texture {
        w: 24,
        h: 4,
        rgb: vec![0xff000000; 24 * 4],
    };
    for row in tex.rgb.as_chunks_mut::<24>().0 {
        row[1] = 0xffffffff;
        row[4..8].fill(0xff00ff00);
        row[20..24].fill(0xffff0000);
    }
    assert_eq!(filtered(&tex, 1. / 24., 0.5), 0x808080);
    assert_eq!(filtered(&tex, (1. - 0.0001) / 6., 0.), 0);
    assert_eq!(filtered(&tex, (1. + 0.0001) / 6., 1.), 0x00ff00);
    assert_eq!(filtered(&tex, 1., 1.), 0xff0000);
    tex.rgb[0] = 0xff6633ff;
    assert_eq!(filtered(&tex, 0., 1.), 0x6633ff);
    assert_eq!(filtered(&tex, 0., 0.75), 0x331a80);
}
