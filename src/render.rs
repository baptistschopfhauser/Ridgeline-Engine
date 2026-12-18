#[path = "bay_render.rs"]
mod bay_render;
#[cfg(windows)]
#[path = "d3d.rs"]
mod d3d;
#[path = "edge_aa.rs"]
mod edge_aa;
#[path = "gi.rs"]
pub mod gi;
#[path = "ground.rs"]
mod ground;
#[path = "shadows.rs"]
mod shadows;
use super::assets::{Data, Library, Mesh, Texture, Tri};
use crate::{
    Drive, Scene,
    lighting::{SPHERE_U, SPHERE_V, Terms},
};
use std::sync::LazyLock;
static CUBE: LazyLock<Mesh> = LazyLock::new(|| {
    super::assets::obj(
        "v -1 -1 -1
v 1 -1 -1
v 1 1 -1
v -1 1 -1
v -1 -1 1
v 1 -1 1
v 1 1 1
v -1 1 1
vt 0 0
vt 1 0
vt 1 1
vt 0 1
f 4/1 3/2 2/3 1/4
f 5/1 6/2 7/3 8/4
f 1/1 2/2 6/3 5/4
f 8/1 7/2 3/3 4/4
f 2/1 3/2 7/3 6/4
f 5/1 8/2 4/3 1/4",
    )
    .unwrap()
});
#[derive(Default)]
pub struct Frame {
    shadows: shadows::Maps,
    pub gi: gi::Cache,
    lit_maps: gi::DisplayMaps,
    vertex_light: Vec<Terms>,
    /// None selects edge filtering for scenes using a GI volume.
    pub edge_aa: Option<bool>,
    edge_filter: edge_aa::Filter,
    sun: crate::lighting::Sun,
    pub shadow_overflow: bool,
    pub material_bakes: usize,
    graph_cache: std::collections::HashMap<crate::graph::Graph, Texture>,
    #[cfg(windows)]
    gpu: Option<d3d::Gpu>,
    #[cfg(windows)]
    retry_pending: bool,
    #[cfg(windows)]
    retry_used: bool,
    #[cfg(all(test, windows))]
    test_factory: Option<fn() -> Result<d3d::Gpu, String>>,
    pub backend_error: Option<String>,
    pub perspective: bool,
    pub diagnostic: u8,
    debug_pass: u8,
    pub collision_view: bool,
    pub drive_pose: Option<([f64; 3], f64)>,
    pub pitch: Option<f64>,
    pub limited: bool,
    budget: usize,
    selection: u32,
    bounds: [usize; 4],
    inv: f32,
    pub rgb: Vec<u32>,
    pub w: usize,
    pub h: usize,
    depth: Vec<f32>,
    pub ids: Vec<u32>,
    pub visible: usize,
    pub culled: usize,
    pub tris: usize,
    pub proxies: usize,
}
static LIGHT_BOX: LazyLock<Mesh> = LazyLock::new(gi::box_mesh);
static DETAILED_SPHERE: LazyLock<Mesh> =
    LazyLock::new(|| crate::lighting::sphere_grid(SPHERE_U * 2, SPHERE_V * 2));
static SPHERE: LazyLock<Mesh> = LazyLock::new(crate::lighting::sphere);
#[derive(Clone, Copy, Default)]
struct Material<'a> {
    atlas: bool,
    reflection: Option<&'a gi::Capture>,
    // Perspective-correct lighting as base + two barycentric deltas.
    smooth: Option<&'a [[f32; 6]; 3]>,
    normal: Option<&'a Texture>,
    finish: Option<crate::lighting::Finish>,
    lamps: &'a [crate::lighting::Lamp],
    exposure: f32,
    terms: crate::lighting::Terms,
    tilt: [f64; 2],
    texture: Option<&'a Texture>,
    uv: [f32; 2],
    tint: Option<u32>,
    color: u32,
    id: u32,
}
struct Camera {
    tilt: (f32, f32),
    inv: f32,
    origin: [f64; 3],
    s: f32,
    c: f32,
    k: f32,
}
impl Camera {
    fn vertex(&self, [x, y, z]: [f32; 3], uv: [f32; 2]) -> [f32; 5] {
        let f = self.c * z - self.s * x;
        [
            self.c * x + self.s * z,
            self.tilt.0 * f - self.tilt.1 * y,
            self.tilt.1 * f + self.tilt.0 * y,
            uv[0],
            uv[1],
        ]
    }
    fn screen(&self, [x, y, z, u, v]: [f32; 5], w: usize, h: usize) -> [f32; 5] {
        let inv_w = 1. / (1. - self.inv * z).max(0.08);
        [
            w as f32 * 0.5 + self.k * x * inv_w,
            h as f32 * 0.5 + self.k * y * inv_w,
            z * inv_w,
            u * inv_w,
            v * inv_w,
        ]
    }
    // Clip in camera space before division, preserving attributes at intersections.
    fn clip<const N: usize>(&self, input: &[[f32; N]], out: &mut [[f32; N]; 6]) -> usize {
        let mut n = 0;
        let mut prev = input[input.len() - 1];
        for &p in input {
            let inside = p[2] * self.inv <= 0.92;
            if inside != (prev[2] * self.inv <= 0.92) {
                let t = (0.92 / self.inv - prev[2]) / (p[2] - prev[2]);
                out[n] = std::array::from_fn(|j| prev[j] + t * (p[j] - prev[j]));
                n += 1
            }
            if inside {
                out[n] = p;
                n += 1
            }
            prev = p
        }
        n
    }
}
fn shade(c: u32, f: u32) -> u32 {
    ((((c & 0xff00ff) * f) >> 8) & 0xff00ff) | ((((c & 0xff00) * f) >> 8) & 0xff00)
}
impl Frame {
    pub fn gpu_active(&self) -> bool {
        #[cfg(windows)]
        {
            self.gpu.is_some()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
    pub fn set_gpu(&mut self, enable: bool) {
        self.backend_error = None;
        #[cfg(windows)]
        {
            self.retry_pending = false;
            self.retry_used = false;
            self.gpu = None;
            if enable {
                self.start_device();
            }
        }
        #[cfg(not(windows))]
        if enable {
            self.backend_error = Some("D3D11 preview requires Windows".into());
        }
    }
    #[cfg(windows)]
    fn start_device(&mut self) {
        let create = || d3d::Gpu::new(false);
        #[cfg(test)]
        let create = self.test_factory.unwrap_or(create);
        match create() {
            Ok(device) => {
                self.gpu = Some(device);
                self.backend_error = None;
            }
            Err(reason) => self.backend_error = Some(reason),
        }
    }
    pub fn dispatch_ms(&self) -> Option<f64> {
        #[cfg(windows)]
        if let Some(gpu) = &self.gpu {
            return gpu.dispatch_ms;
        }
        None
    }
    pub fn readback_bytes(&self) -> usize {
        #[cfg(windows)]
        if let Some(gpu) = &self.gpu {
            return gpu.readback_bytes();
        }
        0
    }
    pub fn allocated_bytes(&self) -> usize {
        self.gi.bytes()
            + self.lit_maps.bytes()
            + self.edge_filter.bytes()
            + self.vertex_light.capacity() * size_of::<Terms>()
            + self.shadows.bytes()
            + self.material_bytes()
            + 4 * (self.rgb.capacity() + self.depth.capacity() + self.ids.capacity())
    }
    pub fn editor() -> Self {
        Self {
            perspective: true,

            ..Self::default()
        }
    }
    fn reset(&mut self, w: usize, h: usize) {
        self.limited = false;
        self.budget = (w * h * 20).clamp(1_000_000, 100_000_000);
        self.w = w;
        self.h = h;
        let n = w * h;
        self.rgb.resize(n, 0);
        self.depth.resize(n, 0.);
        self.ids.resize(n, 0);
        self.depth.fill(f32::NEG_INFINITY);
        self.ids.fill(0);
        self.visible = 0;
        self.culled = 0;
        self.tris = 0;
        self.proxies = 0;
    }
    fn raster(&mut self, [a, b, c]: Tri, mat: &Material, light: u32) {
        let (u, v, r, s) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
        let area = u * s - v * r;
        if area.abs() < 0.001 {
            return;
        }
        let bounds = |i: usize, n: usize| {
            (a[i].min(b[i]).min(c[i]) as usize)..((a[i].max(b[i]).max(c[i]).ceil() as usize).min(n))
        };
        let xs = bounds(0, self.w);
        if xs.is_empty() {
            return;
        }
        let solid = if mat.smooth.is_some() || mat.texture.is_some() || self.gpu_active() {
            0
        } else if mat.terms.flags != 0 {
            mat.terms.evaluate(mat.color)
        } else {
            shade(mat.color, light)
        };
        let ys = bounds(1, self.h);
        let work = xs.len() * ys.len();
        if work > self.budget {
            self.limited = true;
            return;
        }
        self.budget -= work;
        if mat.id == self.selection && mat.id != 0 {
            self.bounds[0] = self.bounds[0].min(xs.start);
            self.bounds[1] = self.bounds[1].min(ys.start);
            self.bounds[2] = self.bounds[2].max(xs.end);
            self.bounds[3] = self.bounds[3].max(ys.end);
        }
        #[cfg(windows)]
        if let Some(gpu) = &mut self.gpu {
            gpu.triangle([a, b, c], mat, light, xs, ys);
            return;
        }
        let linear = if mat.smooth.is_some() && mat.texture.is_none() {
            crate::lighting::rgb(mat.color)
        } else {
            [0.; 3]
        };
        let inv_area = area.recip();
        // Restrict large triangles to the span crossing each pixel row.
        let edges = [(a, b), (b, c), (c, a)].map(|(from, to)| {
            let (lo, hi) = if from[1] < to[1] {
                (from, to)
            } else {
                (to, from)
            };
            (lo[1], hi[1], lo[0], (hi[0] - lo[0]) / (hi[1] - lo[1]))
        });
        let wire = self.debug_pass == 3 && mat.id != 0;
        let edge = if wire {
            [r.hypot(s), u.hypot(v), (u - r).hypot(v - s)].map(|v| v * inv_area.abs() * 0.8)
        } else {
            [0.; 3]
        };
        for y in ys {
            let dy = y as f32 + 0.5 - a[1];
            let mut range = xs.clone();
            if xs.len() > 40 {
                let scan = y as f32 + 0.5;
                let (mut left, mut right) = (f32::INFINITY, f32::NEG_INFINITY);
                for (low, high, x, slope) in edges {
                    if scan >= low && scan < high {
                        let at = x + (scan - low) * slope;
                        left = left.min(at);
                        right = right.max(at);
                    }
                }
                if left <= right {
                    range.start = range.start.max((left - 1.) as usize);
                    range.end = range.end.min((right + 2.) as usize);
                }
            }
            for x in range {
                let dx = x as f32 + 0.5 - a[0];
                let l = (dx * s - dy * r) * inv_area;
                let m = (dy * u - dx * v) * inv_area;
                if l < -0.00001 || m < -0.00001 || l + m > 1.00001 {
                    continue;
                }
                let at = y * self.w + x;
                let interp = |i: usize| a[i] + l * (b[i] - a[i]) + m * (c[i] - a[i]);
                let z = interp(2);
                if z <= self.depth[at] {
                    continue;
                }
                let light_pixel = |delta: &[[f32; 6]; 3], base: [f32; 3]| {
                    let w = 1. / (1. + self.inv * z).max(0.000001);
                    let term = |i: usize| (delta[0][i] + l * delta[1][i] + m * delta[2][i]) * w;
                    Terms {
                        mul: std::array::from_fn(term),
                        add: std::array::from_fn(|i| term(i + 3)),
                        flags: 1,
                    }
                    .evaluate_linear(base)
                };
                let color = if mat.atlas {
                    let w = 1. / (1. + self.inv * z).max(0.000001);
                    gi::filtered(mat.texture.unwrap(), interp(3) * w, interp(4) * w)
                } else if let Some(t) = mat.texture {
                    let idx = |uv: f32, n: usize| {
                        (((if mat.terms.flags & 2 != 0 {
                            uv.clamp(0., 1.)
                        } else {
                            uv - uv.floor()
                        }) * n as f32) as usize)
                            .min(n - 1)
                    };
                    let w = 1. / (1. + self.inv * z).max(0.000001);
                    let p =
                        t.rgb[idx(interp(3) * w, t.w) + (t.h - 1 - idx(interp(4) * w, t.h)) * t.w];
                    if p >> 24 < 128 && mat.terms.flags & 4 == 0 {
                        continue;
                    }
                    let color = if let Some(tint) = mat.tint {
                        let channel = |shift: u32| {
                            (((p >> shift) & 255) * ((tint >> shift) & 255) / 255) << shift
                        };
                        channel(0) | channel(8) | channel(16)
                    } else {
                        p
                    };
                    if let Some(delta) = mat.smooth {
                        light_pixel(delta, crate::lighting::rgb(color))
                    } else if mat.terms.flags != 0 {
                        mat.terms.evaluate(color)
                    } else {
                        shade(color, light)
                    }
                } else if let Some(delta) = mat.smooth {
                    light_pixel(delta, linear)
                } else {
                    solid
                };
                self.depth[at] = z;
                self.ids[at] = mat.id;
                self.rgb[at] = if wire {
                    if l < edge[0] || m < edge[1] || 1. - l - m < edge[2] {
                        0x6aedd2
                    } else {
                        0x192331
                    }
                } else {
                    color
                };
            }
        }
    }
    /// Clip lighting together with position and UV. Each vertex holds linear
    /// diffuse and specular terms, before albedo and display conversion.
    fn smooth_triangle(&mut self, cam: &Camera, points: Tri, terms: [Terms; 3], mat: &Material) {
        let input: [[f32; 11]; 3] = std::array::from_fn(|i| {
            let mut v = [0.; 11];
            v[..5].copy_from_slice(&points[i]);
            v[5..8].copy_from_slice(&terms[i].mul);
            v[8..].copy_from_slice(&terms[i].add);
            v
        });
        let mut clipped = [[0.; 11]; 6];
        let vertices = if points.iter().any(|v| v[2] * cam.inv > 0.92) {
            let count = cam.clip(&input, &mut clipped);
            &clipped[..count]
        } else {
            &input[..]
        };
        for j in 2..vertices.len() {
            let tri = [vertices[0], vertices[j - 1], vertices[j]];
            let screen = tri.map(|v| cam.screen([v[0], v[1], v[2], v[3], v[4]], self.w, self.h));
            let mut gradients: [[f32; 6]; 3] = std::array::from_fn(|i| {
                let q = 1. + screen[i][2] * cam.inv;
                std::array::from_fn(|k| tri[i][5 + k] * q)
            });
            for k in 0..6 {
                gradients[1][k] -= gradients[0][k];
                gradients[2][k] -= gradients[0][k];
            }
            self.raster(
                screen,
                &Material {
                    smooth: Some(&gradients),
                    terms: terms[0],
                    ..*mat
                },
                256,
            );
        }
    }
    fn draw(
        &mut self,
        cam: &Camera,
        position: [f64; 3],
        size: [f64; 3],
        angle: f64,
        mesh: &Mesh,
        mat: Material,
    ) {
        let offset: [f32; 3] = std::array::from_fn(|i| (position[i] - cam.origin[i]) as f32);
        let scale = size.map(|v| v as f32);
        let [x, y, z, _, _] = cam.vertex(offset, [0.; 2]);
        let sphere = scale.iter().map(|x| x * x).sum::<f32>().sqrt() * 0.5;
        let far_w = (1. - (z - sphere) * cam.inv).max(0.08);
        if (z - sphere) * cam.inv > 0.92
            || (x.abs() - sphere) * cam.k > self.w as f32 * 0.5 * far_w
            || (y.abs() - sphere) * cam.k > self.h as f32 * 0.5 * far_w
        {
            self.culled += 1;
            return;
        }
        let radius = sphere * cam.k / (1. - cam.inv * (z + sphere)).max(0.08);
        self.visible += 1;
        let mesh = if mesh.tris.len() > 32 && (radius < 9. || self.tris + mesh.tris.len() > 500000)
        {
            self.proxies += 1;
            &*CUBE
        } else {
            mesh
        };
        // Keep the original mesh for distant and thumbnail spheres. Refinement
        // is view-dependent, so saved scenes and the ray-query budget stay stable.
        let can_cull_box = mat.atlas && (z + sphere) * cam.inv <= 0.92;
        let sphere = mat.finish.is_some_and(|m| m.sphere) && std::ptr::eq(mesh, &*SPHERE);
        let detail = sphere && radius > 94. && self.tris + DETAILED_SPHERE.tris.len() <= 500_000;
        let mesh = if detail { &*DETAILED_SPHERE } else { mesh };
        let smooth = sphere && mat.normal.is_none() && self.debug_pass == 0;
        let (cols, rows) = if detail {
            (SPHERE_U * 2, SPHERE_V * 2)
        } else {
            (SPHERE_U, SPHERE_V)
        };
        if smooth {
            self.vertex_light.clear();
            self.vertex_light
                .resize(cols * (rows + 1), Terms::default());
        }
        self.tris += mesh.tris.len();
        let (sin, cos) = (angle as f32).sin_cos();
        let (pitch_s, pitch_c) = (mat.tilt[0].to_radians() as f32).sin_cos();
        let (roll_s, roll_c) = (mat.tilt[1].to_radians() as f32).sin_cos();
        let rotate = |[x, y, z]: [f32; 3]| {
            let (y, z) = (pitch_c * y - pitch_s * z, pitch_s * y + pitch_c * z);
            let (x, y) = (roll_c * x - roll_s * y, roll_s * x + roll_c * y);
            [x * cos - z * sin, y, z * cos + x * sin]
        };
        for tri in &mesh.tris {
            if self.limited {
                break;
            }
            let world = tri.map(|[x, y, z, _, _]| {
                let [a, b, c] = rotate([x * scale[0], y * scale[1], z * scale[2]]);
                [offset[0] + a, offset[1] + b, offset[2] + c]
            });
            let diff =
                |i: usize| -> [f32; 3] { std::array::from_fn(|j| world[i][j] - world[0][j]) };
            let ([a, b, c], [d, e, f]) = (diff(1), diff(2));
            let [x, y, z] = [b * f - c * e, c * d - a * f, a * e - b * d];
            let len = (x * x + y * y + z * z).sqrt();
            if len < 1e-10 {
                continue;
            }
            let dot = (-0.46 * x + 0.82 * y + 0.33 * z) / len;
            let mut light = (115. + 135. * dot.abs().min(1.)) as u32;
            let mut mat = mat;
            let mut lighting = None;
            if self.debug_pass != 0 && mat.id != 0 {
                light = 256;
                if self.debug_pass == 2 {
                    let [a, b, c] = [x, y, z].map(|v| ((v / len * 0.5 + 0.5) * 255.) as u32);
                    mat.color = a << 16 | b << 8 | c;
                    mat.texture = None;
                } else if self.debug_pass == 4 {
                    let score = usize::from(mat.texture.is_some())
                        + usize::from(mat.normal.is_some()) * 2
                        + mat.finish.map_or(0, |m| {
                            2 + mat.lamps.len() + usize::from(m.coat) + usize::from(m.anisotropic)
                        });
                    mat.color = match score {
                        0..=1 => 0x46df9f,
                        2..=3 => 0xe3e563,
                        4..=6 => 0xff9745,
                        _ => 0xec4656,
                    };
                    mat.texture = None;
                }
            } else if mat.atlas {
                if can_cull_box {
                    let dir = [-cam.s * cam.tilt.1, cam.tilt.0, cam.c * cam.tilt.1];
                    let eye = std::array::from_fn(|i| dir[i] - world[0][i] * cam.inv);
                    if crate::lighting::dot([x, y, z], eye) <= 0. {
                        continue;
                    }
                }
                light = 256;
            } else if let Some(m) = mat.finish {
                use crate::lighting::{illuminate, unit};
                let pos = std::array::from_fn(|i| (world[0][i] + world[1][i] + world[2][i]) / 3.);
                let n = if sphere {
                    unit(rotate(std::array::from_fn(|i| {
                        (tri[0][i] + tri[1][i] + tri[2][i]) / scale[i]
                    })))
                } else {
                    unit([x, y, z])
                };
                let dir = [-cam.s * cam.tilt.1, cam.tilt.0, cam.c * cam.tilt.1];
                let v = unit(std::array::from_fn(|i| dir[i] - pos[i] * cam.inv));
                // Only cull the closed procedural sphere. Imported models may be
                // two-sided. Alpha-masked spheres still need their far surface.
                if sphere
                    && (mat.texture.is_none() || m.opaque)
                    && crate::lighting::dot([x, y, z], v) <= 0.
                {
                    continue;
                }
                let shade_at = |pos: [f32; 3], n: [f32; 3], v: [f32; 3]| {
                    let mut sun = self.sun;
                    let visible = self.shadows.visibility(pos, mat.id);
                    sun.power = sun.power.map(|v| v * visible);
                    let oriented = if crate::lighting::dot(n, v) < 0. {
                        n.map(|v| -v)
                    } else {
                        n
                    };
                    sun.diffuse = self.gi.sample(pos, oriented);
                    sun.reflection = mat.reflection.map(|capture| capture.sample(oriented, v));
                    illuminate(m, mat.lamps, mat.exposure, pos, n, v, sun)
                };
                if smooth {
                    lighting = Some(std::array::from_fn(|i| {
                        let vertex = tri[i];
                        let j = (vertex[4] * rows as f32).round() as usize;
                        let k = if j == 0 || j == rows {
                            0
                        } else {
                            (vertex[3] * cols as f32).round() as usize % cols
                        };
                        let cached = &mut self.vertex_light[j * cols + k];
                        if cached.flags == 0 {
                            // Inverse transpose of the object's rotation and non-uniform scale.
                            let normal =
                                unit(rotate(std::array::from_fn(|a| vertex[a] / scale[a])));
                            let eye = unit(std::array::from_fn(|a| dir[a] - world[i][a] * cam.inv));
                            *cached = shade_at(world[i], normal, eye);
                        }
                        *cached
                    }));
                } else {
                    let n = if let Some(map) = mat.normal {
                        mapped_normal(n, world, tri, map, mat.uv, m.clamp)
                    } else {
                        n
                    };
                    mat.terms = shade_at(pos, n, v);
                }
            }
            let points: Tri = std::array::from_fn(|i| {
                cam.vertex(world[i], [tri[i][3] * mat.uv[0], tri[i][4] * mat.uv[1]])
            });
            if let Some(terms) = lighting {
                self.smooth_triangle(cam, points, terms, &mat);
            } else if points.iter().all(|p| p[2] * cam.inv <= 0.92) {
                self.raster(points.map(|v| cam.screen(v, self.w, self.h)), &mat, light)
            } else {
                let mut clipped = [[0.; 5]; 6];
                let n = cam.clip(&points, &mut clipped);
                for p in &mut clipped[..n] {
                    *p = cam.screen(*p, self.w, self.h)
                }
                for j in 2..n {
                    self.raster([clipped[0], clipped[j - 1], clipped[j]], &mat, light)
                }
            }
        }
    }
    /// Draw a frame into reusable packed 0xRRGGBB pixels. View is the camera
    /// target in world units, yaw in radians and scale in pixels per unit.
    /// Picking uses zero for background and a one-based scene object index.
    pub fn scene(
        &mut self,
        dim: (usize, usize),
        scene: &Scene,
        lib: &Library,
        view: ([f64; 3], f64, f64),
        sel: Option<usize>,
        drive: Option<&Drive>,
    ) {
        let (w, h) = dim;
        self.material_bakes = 0;
        self.reset(w, h);
        if w == 0 || h == 0 {
            return;
        }
        #[cfg(windows)]
        if std::mem::take(&mut self.retry_pending) {
            self.retry_used = true;
            self.start_device();
        }
        self.debug_pass = if sel.is_some() { self.diagnostic } else { 0 };
        #[cfg(windows)]
        let held = if self.debug_pass == 3 {
            self.gpu.take()
        } else {
            None
        };
        self.selection = sel.map_or(0, |i| i as u32 + 1);
        self.bounds = [w, h, 0, 0];
        let (origin, angle, k) = view;
        let (s, c) = (angle as f32).sin_cos();
        let k = k as f32;
        self.inv = if self.perspective {
            k / (1.25 * h.max(1) as f32)
        } else {
            0.
        };
        let cam = Camera {
            tilt: self.pitch.map_or((0.6, 0.8), |a| (a as f32).sin_cos()),
            origin,
            s,
            c,
            k,
            inv: self.inv,
        };
        #[cfg(windows)]
        if let Some(gpu) = &mut self.gpu {
            gpu.begin(w, h, self.inv);
        }
        self.sun = crate::lighting::Sun::at(scene.game.hour);
        self.gi.update(scene, lib, origin, sel.is_some());
        if scene.game.bay {
            self.boulevard(&cam);
        } else {
            self.floor(&cam, drive.map(|d| d.road_x).or(scene.road.then_some(0.)));
        }
        self.shadow_overflow = !self.shadows.build(scene, lib, origin, sel.is_some());
        let cast = scene.game.sun_shadows && !self.shadow_overflow;
        // The procedural city and vehicle also use object ID zero. Only
        // postpone ground shadows when zero unambiguously means background.
        let late_ground = cast && drive.is_none() && !scene.game.bay;
        if cast && !late_ground {
            self.shade_floor(&cam);
        }
        let visible = |o: &crate::Object| sel.is_none() || !o.surface.hidden;
        for o in &scene.objects {
            if cast {
                break;
            }
            if !visible(o) {
                continue;
            }
            if o.surface.pbr.is_some_and(|p| p.sphere) {
                self.sphere_shadow(&cam, o.position, o.scale);
                continue;
            }
            self.contact(
                &cam,
                o.position,
                o.collision_size(),
                o.rotation.to_radians(),
            );
        }
        if let Some(d) = drive {
            if let Some(r) = &d.rider
                && !r.driving
            {
                self.contact(&cam, r.pos, [0.75, 1.8, 0.52], r.facing);
            }
            for tile in &d.tiles {
                for b in &tile.buildings {
                    self.contact(&cam, b.position, b.size, 0.)
                }
            }
            let (pos, angle) = self.drive_pose.unwrap_or((d.position, d.yaw));
            self.contact(&cam, pos, [1.8, 1., 3.8], angle);
        }
        let lamps: Vec<_> = scene
            .objects
            .iter()
            .filter(|o| visible(o))
            .filter_map(|o| crate::lighting::Lamp::from(o, cam.origin))
            .take(16)
            .collect();
        let maps = self.gi.maps();
        let reflections = self.gi.captures();
        let mut displayed = std::mem::take(&mut self.lit_maps);
        displayed.set_source(maps.clone());
        let mut cache = std::mem::take(&mut self.graph_cache);
        // Keep the active working set. Clearing everything here forced every
        // active graph to bake again after crossing the cache threshold.
        if cache.len() > 128 {
            let active: std::collections::HashSet<_> = scene
                .objects
                .iter()
                .filter(|o| visible(o))
                .filter_map(|o| o.surface.graph.as_ref())
                .collect();
            cache.retain(|graph, _| active.contains(graph));
        }
        for (i, o) in scene.objects.iter().enumerate() {
            if !visible(o) {
                continue;
            }
            if self.collision_view && sel.is_some() {
                let solid = o.surface.collision && o.behavior != crate::runtime::Behavior::Pickup;
                self.draw(
                    &cam,
                    o.position,
                    o.collision_size(),
                    o.rotation.to_radians(),
                    &CUBE,
                    Material {
                        color: if solid { 0x42c9a7 } else { 0xdb7764 },
                        id: i as u32 + 1,
                        ..Default::default()
                    },
                );
                continue;
            }
            let mesh = match o.asset.as_ref().and_then(|id| lib.get(id)) {
                Some(Data::Model(m)) => m,
                _ => &*CUBE,
            };
            let mesh = if o.surface.pbr.is_some_and(|m| m.sphere) {
                &*SPHERE
            } else {
                mesh
            };
            let baked = o.surface.graph.as_ref().and_then(|graph| {
                if !cache.contains_key(graph) {
                    cache.insert(graph.clone(), graph.bake().ok()?);
                    self.material_bakes += 1;
                }
                cache.get(graph)
            });
            let texture = baked.or_else(|| match o.texture.as_ref().and_then(|id| lib.get(id)) {
                Some(Data::Image(t)) => Some(t),
                _ => mesh.embedded.as_ref(),
            });
            let color = if o.asset.is_some() {
                0xa3cadd
            } else {
                [0x97b1cb, 0x7a9cbb, 0xb7c9d6][i % 3]
            };
            if self.debug_pass == 0
                && let Some(map) = maps
                    .as_ref()
                    .and_then(|v| v.get(&o.id))
                    .filter(|m| m.applies(o))
            {
                let albedo = crate::lighting::rgb(o.surface.tint.unwrap_or(color));
                let gain = 4. * scene.game.exposure.exp2() * o.surface.pbr.unwrap_or_default().ao;
                self.draw(
                    &cam,
                    o.position,
                    o.scale,
                    o.rotation.to_radians(),
                    &LIGHT_BOX,
                    Material {
                        atlas: true,
                        texture: Some(displayed.get(o.id, &map.tex, albedo.map(|b| b * gain))),
                        tilt: o.tilt,
                        uv: [1.; 2],
                        id: i as u32 + 1,
                        ..Default::default()
                    },
                );
                continue;
            }
            self.draw(
                &cam,
                o.position,
                o.scale,
                o.rotation.to_radians(),
                mesh,
                Material {
                    atlas: false,
                    reflection: reflections
                        .as_ref()
                        .and_then(|v| v.get(&o.id))
                        .filter(|r| r.applies(o)),
                    smooth: None,
                    texture,
                    normal: o.surface.normal.as_ref().and_then(|id| match lib.get(id) {
                        Some(Data::Image(t)) => Some(t),
                        _ => None,
                    }),
                    finish: o.surface.pbr.or_else(|| {
                        (self.gi.ready() || scene.game.hour.is_some()).then(Default::default)
                    }),
                    lamps: &lamps,
                    exposure: scene.game.exposure,
                    terms: Default::default(),
                    tilt: o.tilt,
                    color: o.surface.tint.unwrap_or(color),
                    uv: o.surface.uv,
                    tint: o.surface.tint,
                    id: i as u32 + 1,
                },
            );
        }
        self.lit_maps = displayed;
        self.graph_cache = cache;
        if scene.game.bay {
            let preview = (scene.game.courier && drive.is_none())
                .then(|| crate::courier::Rider::preview(scene.game.spawn));
            self.city(&cam, drive.or(preview.as_ref()));
        } else if let Some(d) = drive {
            let solid = |color| Material {
                texture: None,
                tilt: [0.; 2],
                uv: [1.; 2],
                tint: None,
                color,
                id: 0,
                ..Default::default()
            };
            for t in &d.tiles {
                for b in &t.buildings {
                    self.draw(&cam, b.position, b.size, 0., &CUBE, solid(0x7794aa));
                }
            }
            let ([x, y, z], angle) = self.drive_pose.unwrap_or((d.position, d.yaw));
            for (height, size, color) in [
                (y, [1.8, 0.75, 3.8], 0xff8a35),
                (y + 0.56, [1.52, 0.58, 2.1], 0x293d54),
            ] {
                self.draw(&cam, [x, height, z], size, angle, &CUBE, solid(color));
            }
        }
        #[cfg(windows)]
        if let Some(gpu) = &mut self.gpu
            && let Err(reason) = gpu.finish(&mut self.rgb, &mut self.ids, &self.depth)
        {
            let removed = gpu.removal_reason();
            self.gpu = None;
            self.backend_error = Some(match removed {
                Some(hr) => format!("Device lost 0x{hr:08x}"),
                None => reason,
            });
            // Finish this frame on CPU before scheduling a single retry.
            self.scene(dim, scene, lib, view, sel, drive);
            self.retry_pending = removed.is_some() && !self.retry_used;
            return;
        }
        #[cfg(windows)]
        if held.is_some() {
            self.gpu = held;
        }
        if late_ground {
            self.shade_floor(&cam);
        }
        if self.debug_pass == 0 && !self.collision_view && self.edge_aa.unwrap_or(self.gi.ready()) {
            self.edge_filter.run(&mut self.rgb, w, h);
        }
        if let Some(i) = sel.filter(|_| drive.is_none()) {
            let id = i as u32 + 1;
            let [x0, y0, x1, y1] = self.bounds;
            for y in y0.max(1)..y1.min(h.saturating_sub(1)) {
                for x in x0.max(1)..x1.min(w.saturating_sub(1)) {
                    let j = y * w + x;
                    if self.ids[j] == id
                        && [j - 1, j + 1, j - w, j + w]
                            .iter()
                            .any(|&p| self.ids[p] != id)
                    {
                        self.rgb[j] = 0xffbf57
                    }
                }
            }
        }
    }
}
pub const THUMB: usize = 64;
pub fn preview(data: &Data) -> Vec<u32> {
    inspect(data, THUMB, 0.64, 1.)
}
pub fn inspect(data: &Data, size: usize, angle: f32, zoom: f32) -> Vec<u32> {
    let size = size.clamp(1, 1024);
    let zoom = zoom.clamp(0.5, 4.);
    let mut f = Frame::default();
    f.reset(size, size);
    f.rgb.fill(0x22252c);
    match data {
        Data::Model(m) => {
            let (s, c) = angle.sin_cos();
            f.draw(
                &Camera {
                    tilt: (0.6, 0.8),
                    origin: [0.; 3],
                    s,
                    c,
                    k: size as f32 * 0.125 * zoom,
                    inv: 0.,
                },
                [0.; 3],
                m.size,
                0.,
                m,
                Material {
                    color: 0x84b9ee,
                    texture: m.embedded.as_ref(),
                    tilt: [0.; 2],
                    uv: [1.; 2],
                    tint: None,
                    id: 1,
                    ..Default::default()
                },
            );
        }
        Data::Image(t) => {
            let k = size as f32 / t.w.max(t.h) as f32 * zoom;
            for y in 0..size {
                for x in 0..size {
                    let uv = |x: usize, n: usize| {
                        ((x as f32 + 0.5 - size as f32 * 0.5) / k + n as f32 * 0.5).floor() as isize
                    };
                    let (u, v) = (uv(x, t.w), uv(y, t.h));
                    if u >= 0 && u < t.w as isize && v >= 0 && v < t.h as isize {
                        let px = t.rgb[v as usize * t.w + u as usize];
                        f.rgb[y * size + x] = if px >> 24 < 128 {
                            if (x / 8 + y / 8) % 2 == 0 {
                                0x334258
                            } else {
                                0x253147
                            }
                        } else {
                            px & 0xffffff
                        }
                    }
                }
            }
        }
    }
    f.rgb
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clip_near_preserves_uv() {
        let c = Camera {
            tilt: (0.6, 0.8),
            inv: 0.1,
            k: 5.,
            s: 0.,
            c: 1.,
            origin: [0.; 3],
        };
        let mut out = [[0.; 5]; 6];
        let input = [
            [0., 0., 0., 0., 0.],
            [8., 0., 0., 1., 0.],
            [0., 4., 18.4, 0., 1.],
        ];
        let n = c.clip(&input, &mut out);
        assert_eq!(n, 4);
        assert!(out[..n].iter().all(|v| v[2] <= 9.2001));
        assert!((out[0][4] - 0.5).abs() < 0.0001);
        assert!(
            out[..n]
                .iter()
                .flat_map(|&v| c.screen(v, 640, 480))
                .all(f32::is_finite)
        );
    }
    #[test]
    fn viewport_and_selection_survive_zoom() {
        let mut f = Frame::editor();
        let s = Scene::default();
        for zoom in [2., 13., 50., 100.] {
            f.scene(
                (300, 184),
                &s,
                &Library::default(),
                (s.objects[0].position, 0.8, zoom),
                Some(0),
                None,
            );
            assert_eq!(f.ids[92 * 300 + 150], 1);
        }
    }
}

#[cfg(all(test, windows))]
#[test]
fn d3d_parity() {
    let mut f = Frame::editor();
    let s = Scene::default();
    let lib = Library::default();
    let mut cpu = Frame::editor();
    for warp in [false, true] {
        let device = d3d::Gpu::new(warp);
        if !warp && device.is_err() {
            println!("No hardware backend: {:?}", device.err());
            continue;
        }
        f.gpu = Some(device.unwrap());
        for dim in [(641, 359), (320, 180), (480, 270)] {
            for frame in [&mut cpu, &mut f] {
                frame.scene(
                    dim,
                    &s,
                    &lib,
                    (s.objects[0].position, 0.5, 12.),
                    Some(0),
                    None,
                );
            }
            assert!(f.gpu_active(), "{:?}", f.backend_error);
            let hits = cpu.ids.iter().filter(|&&id| id != 0).count();
            let diff = cpu.ids.iter().zip(&f.ids).filter(|(a, b)| a != b).count();
            println!("warp={warp} {dim:?} hits {hits} diff {diff}");
            assert!(hits > 500 && diff < hits / 100 + 1);
            assert_eq!(f.ids[dim.0 * (dim.1 / 2) + dim.0 / 2], 1);
        }
    }
}

#[cfg(all(test, windows))]
#[test]
fn gpu_budget_falls_back() {
    let mut f = Frame::editor();
    f.gpu = Some(d3d::Gpu::new(true).unwrap());
    let mut s = Scene::default();
    s.objects = vec![s.objects[0].clone(); 200];
    let view = (s.objects[0].position, 0.5, 0.2);
    f.scene((128, 128), &s, &Library::default(), view, None, None);
    assert!(!f.gpu_active());
    assert!(f.backend_error.is_some());
    let mut cpu = Frame::editor();
    cpu.scene((128, 128), &s, &Library::default(), view, None, None);
    assert_eq!(f.rgb, cpu.rgb);
}

#[cfg(all(test, windows))]
#[test]
fn gpu_start_failure_preserves_cpu_frame() {
    let mut f = Frame::editor();
    f.test_factory = Some(|| Err("No adapter".into()));
    f.set_gpu(true);
    let s = Scene::default();
    let mut cpu = Frame::editor();
    for frame in [&mut f, &mut cpu] {
        frame.scene(
            (320, 180),
            &s,
            &Library::default(),
            (s.objects[0].position, 0.5, 12.),
            Some(0),
            None,
        );
    }
    assert_eq!(f.backend_error.as_deref(), Some("No adapter"));
    assert_eq!(f.rgb, cpu.rgb);
    assert_eq!(f.ids, cpu.ids);
    assert!(!f.retry_pending);
}

#[cfg(all(test, windows))]
#[test]
fn gpu_loss_retries_once_and_respects_cpu_choice() {
    let mut f = Frame::editor();
    f.test_factory = Some(|| d3d::Gpu::new(true));
    let s = Scene::default();
    let draw = |f: &mut Frame, dim| {
        f.scene(
            dim,
            &s,
            &Library::default(),
            (s.objects[0].position, 0.5, 12.),
            Some(0),
            None,
        )
    };
    let mut cpu = Frame::editor();
    draw(&mut cpu, (320, 180));
    f.set_gpu(true);
    for attempt in 0..2 {
        draw(&mut f, (321, 181));
        assert_eq!(f.ids[90 * 321 + 160], 1);
        assert!(f.backend_error.is_none());
        f.gpu.as_mut().unwrap().simulate_loss = true;
        draw(&mut f, (320, 180));
        assert_eq!(f.rgb, cpu.rgb);
        assert_eq!(f.ids, cpu.ids);
        assert!(!f.gpu_active());
        draw(&mut f, (0, 0));
        assert_eq!(f.retry_pending, attempt == 0);
    }
    draw(&mut f, (320, 180));
    assert!(!f.gpu_active());
    f.set_gpu(true);
    f.gpu.as_mut().unwrap().simulate_loss = true;
    draw(&mut f, (320, 180));
    assert!(f.retry_pending);
    f.set_gpu(false);
    draw(&mut f, (320, 180));
    assert!(!f.gpu_active());
    assert!(f.backend_error.is_none());
}

#[cfg(all(test, windows))]
#[test]
fn gpu_compact_and_wide_picking() {
    let mut gpu = d3d::Gpu::new(true).unwrap();
    for count in [255, 256, 1, 0] {
        gpu.begin(257, 2, 0.);
        for i in 0..count {
            let x = i as f32;
            let mat = Material {
                texture: None,
                tilt: [0.; 2],
                uv: [1.; 2],
                tint: None,
                color: 0,
                id: i as u32 * 65537,
                ..Default::default()
            };
            gpu.triangle(
                [
                    [x, 0., 1., 0., 0.],
                    [x + 1.25, 0., 1., 0., 0.],
                    [x, 1.25, 1., 0., 0.],
                ],
                &mat,
                256,
                i..i + 1,
                0..2,
            );
        }
        let mut rgb = [123; 514];
        let mut ids = [0; 514];
        gpu.finish(&mut rgb, &mut ids, &[0.; 514]).unwrap();
        assert_eq!(gpu.readback_bytes(), 514 * if count > 255 { 8 } else { 4 });
        for i in 0..count {
            assert_eq!(ids[i], i as u32 * 65537);
            assert_eq!(rgb[i], 0);
        }
        assert!(rgb[count..].iter().all(|&x| x == 123));
    }
}

// One tangent-space sample per triangle, shared with the D3D11 path.
fn mapped_normal(
    n: [f32; 3],
    p: [[f32; 3]; 3],
    tri: &Tri,
    map: &Texture,
    repeat: [f32; 2],
    clamp: bool,
) -> [f32; 3] {
    use crate::lighting::{dot, unit};
    let uv = |j: usize| [tri[j][3] - tri[0][3], tri[j][4] - tri[0][4]];
    let [u, v] = uv(1);
    let [a, b] = uv(2);
    let det = u * b - a * v;
    if det.abs() < 1e-9 {
        return n;
    }
    let tangent = unit(std::array::from_fn(|i| {
        ((p[1][i] - p[0][i]) * b - (p[2][i] - p[0][i]) * v) / det
    }));
    let t = unit(std::array::from_fn(|i| tangent[i] - dot(n, tangent) * n[i]));
    let bit = [
        n[1] * t[2] - n[2] * t[1],
        n[2] * t[0] - n[0] * t[2],
        n[0] * t[1] - n[1] * t[0],
    ];
    let idx = |i: usize, size: usize| {
        let coord = tri.iter().map(|q| q[i + 3]).sum::<f32>() * repeat[i] / 3.;
        let v = if clamp {
            coord.clamp(0., 1.)
        } else {
            coord.rem_euclid(1.)
        };
        ((v * size as f32) as usize).min(size - 1)
    };
    let rgb = map.rgb[idx(0, map.w) + (map.h - 1 - idx(1, map.h)) * map.w];
    let [x, y, z] = [16, 8, 0].map(|s| ((rgb >> s) & 255) as f32 / 127.5 - 1.);
    unit(std::array::from_fn(|i| {
        x * t[i] + y * bit[i] * det.signum() + z * n[i]
    }))
}
#[test]
fn tangent_map_and_missing_uv() {
    let map = Texture {
        w: 1,
        h: 1,
        rgb: vec![0xffff8080],
    };
    let p = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
    let n = [0., 0., 1.];
    let mut tri = [[0.; 5]; 3];
    assert_eq!(mapped_normal(n, p, &tri, &map, [1.; 2], false), n);
    tri[1][3] = 1.;
    tri[2][4] = 1.;
    assert!(mapped_normal(n, p, &tri, &map, [1.; 2], false)[0] > 0.99);
}

#[cfg(windows)]
impl Frame {
    pub fn reload_tiles(&mut self, src: &[u8]) -> Result<(), String> {
        self.gpu
            .as_mut()
            .ok_or("Enable D3D11 with F8 first")?
            .reload(src)
    }
}

/// Snap against original triangles, independent of render-scale LOD.
pub fn snap_target(
    scene: &Scene,
    lib: &Library,
    selected: usize,
    vertex: bool,
) -> Option<[f64; 3]> {
    let active = scene.objects.get(selected)?;
    let mut from = active.pivot_world();
    if !vertex {
        from = active.position;
        from[1] -= active.collision_size()[1] * 0.5;
    }
    let mut best = f64::INFINITY;
    let mut result = None;
    for (i, o) in scene.objects.iter().enumerate() {
        if i == selected || o.surface.hidden {
            continue;
        }
        let mesh = if o.surface.pbr.is_some_and(|p| p.sphere) {
            &*SPHERE
        } else if let Some(Data::Model(m)) = o.asset.as_ref().and_then(|id| lib.get(id)) {
            m
        } else {
            &*CUBE
        };
        let axes = o.axes();
        for tri in &mesh.tris {
            let world = tri.map(|p| -> [f64; 3] {
                std::array::from_fn(|k| {
                    o.position[k]
                        + (0..3)
                            .map(|j| axes[j][k] * p[j] as f64 * o.scale[j])
                            .sum::<f64>()
                })
            });
            if vertex {
                for p in world {
                    let dist = (0..3).map(|k| (p[k] - from[k]).powi(2)).sum::<f64>();
                    if dist < best {
                        best = dist;
                        result = Some(std::array::from_fn(|k| active.position[k] + p[k] - from[k]));
                    }
                }
            } else {
                let [a, b, c] = world;
                let (u, v, r, s) = (b[0] - a[0], b[2] - a[2], c[0] - a[0], c[2] - a[2]);
                let det = u * s - r * v;
                if det.abs() < 1e-12 {
                    continue;
                }
                let (x, z) = (from[0] - a[0], from[2] - a[2]);
                let l = (x * s - z * r) / det;
                let m = (z * u - x * v) / det;
                if l < -1e-8 || m < -1e-8 || l + m > 1.00000001 {
                    continue;
                }
                let distance = from[1] - (a[1] + l * (b[1] - a[1]) + m * (c[1] - a[1]));
                if distance >= 0. && distance < best {
                    best = distance;
                    let mut p = active.position;
                    p[1] -= distance;
                    result = Some(p);
                }
            }
        }
    }
    result
}
#[test]
fn snap_to_rotated_mesh_and_vertex() {
    let mut s = Scene::default();
    s.objects.truncate(2);
    s.objects[0].position = [0., 10., 0.];
    s.objects[0].scale = [2.; 3];
    s.objects[1].position = [0.; 3];
    s.objects[1].scale = [6., 2., 6.];
    s.objects[1].tilt[1] = 30.;
    let lib = Library::default();
    let p = snap_target(&s, &lib, 0, false).unwrap();
    assert!((p[1] - 1. - 1. / 30f64.to_radians().cos()).abs() < 1e-6);
    let v = snap_target(&s, &lib, 0, true).unwrap();
    assert_eq!(v[2].abs(), 3.);
    s.objects[1].surface.hidden = true;
    assert_eq!(snap_target(&s, &lib, 0, true), None);
}

#[test]
fn diagnostics_keep_picks_and_leave_play_lit() {
    let scene = Scene::default();
    let lib = Library::default();
    let mut frame = Frame::editor();
    let view = (scene.objects[0].position, 0.3, 10.);
    let draw = |f: &mut Frame, sel| f.scene((320, 180), &scene, &lib, view, sel, None);
    draw(&mut frame, None);
    let lit = frame.rgb.clone();
    let ids = frame.ids.clone();
    let mut colors = std::collections::HashSet::new();
    for mode in 1..=4 {
        frame.diagnostic = mode;
        draw(&mut frame, Some(0));
        assert_eq!(frame.ids, ids);
        assert!(colors.insert(frame.rgb.clone()));
        draw(&mut frame, None);
        assert_eq!(frame.rgb, lit);
    }
}

#[path = "sweep.rs"]
mod sweep;
pub use sweep::camera_cast;

impl Frame {
    pub fn material_bytes(&self) -> usize {
        self.graph_cache
            .values()
            .map(|t| t.rgb.capacity() * std::mem::size_of::<u32>())
            .sum()
    }
    pub fn cached_graphs(&self) -> usize {
        self.graph_cache.len()
    }
}

#[test]
fn material_working_set_survives_threshold() {
    use crate::graph::{Graph, Node};
    let mut s = Scene {
        version: 3,
        ..Default::default()
    };
    let template = s.objects[0].clone();
    s.objects = (1..=128)
        .map(|id| {
            let mut o = template.clone();
            o.id = id;
            o.surface.graph = Some(Graph {
                version: 2,
                preset: 0,
                nodes: vec![Node::Color(id), Node::Output(0)],
            });
            o
        })
        .collect();
    let mut f = Frame::editor();
    let lib = Library::default();
    let draw =
        |f: &mut Frame, s: &Scene| f.scene((48, 32), s, &lib, ([0.; 3], 0., 1.), Some(0), None);
    s.validate().unwrap();
    let mut previous = s.clone();
    previous.objects.truncate(1);
    previous.objects[0].surface.graph = Some(Graph::preset(3));
    previous.validate().unwrap();
    draw(&mut f, &previous);
    draw(&mut f, &s);
    assert_eq!(f.material_bakes, 128);
    assert_eq!(f.material_bytes(), 129 * 128 * 128 * 4);
    let image = f.rgb.clone();
    draw(&mut f, &s);
    assert_eq!(f.material_bakes, 0);
    assert_eq!(f.rgb, image);
    s.objects[0].surface.graph = Some(Graph::preset(1));
    draw(&mut f, &s);
    assert_eq!(f.material_bakes, 1);
    s.objects.truncate(1);
    draw(&mut f, &s);
    assert_eq!(f.cached_graphs(), 1);
    assert_eq!(f.material_bakes, 0);
}

#[test]
fn smooth_ellipsoid_clips_and_keeps_stable_picks() {
    let mut scene = Scene {
        version: 3,
        ..Default::default()
    };
    scene.objects.truncate(1);
    let obj = &mut scene.objects[0];
    obj.position = [0., 2., 0.];
    obj.scale = [2.5, 2., 1.5];
    obj.rotation = 22.;
    obj.tilt = [13., -18.];
    let m = obj.surface.pbr.get_or_insert_default();
    m.sphere = true;
    m.metallic = 0.8;
    m.roughness = 0.3;
    let mut cpu = Frame::editor();
    cpu.pitch = Some(0.);
    let lib = Library::default();
    #[cfg(windows)]
    let mut gpu = Frame::editor();
    #[cfg(windows)]
    {
        gpu.pitch = cpu.pitch;
        gpu.gpu = Some(d3d::Gpu::new(true).unwrap());
    }
    for (zoom, tris) in [(25., 1216), (90., 4992), (240., 4992)] {
        let view = ([0., 2., 0.], 0., zoom);
        let dim = (288, 180);
        cpu.scene(dim, &scene, &lib, view, None, None);
        assert_eq!(cpu.tris, tris);
        assert!(!cpu.limited);
        let unique: std::collections::BTreeSet<_> = cpu
            .rgb
            .iter()
            .zip(&cpu.ids)
            .filter(|(_, id)| **id == 1)
            .map(|(&c, _)| c)
            .collect();
        assert!(unique.len() > 64);
        #[cfg(windows)]
        {
            gpu.scene(dim, &scene, &lib, view, None, None);
            assert!(gpu.gpu_active());
            assert!(
                cpu.ids.iter().zip(&gpu.ids).filter(|(a, b)| a != b).count() < dim.0 * dim.1 / 1000
            );
            assert!(
                cpu.rgb.iter().zip(&gpu.rgb).filter(|(a, b)| a != b).count() < dim.0 * dim.1 / 100
            );
        }
    }
}
