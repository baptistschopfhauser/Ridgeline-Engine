//! Linear-light GGX. World distances are metres, exposure is in stops.
//! The BRDF is affine in base colour under Schlick Fresnel, so lighting
//! can be shared by the CPU and compute shader before sampling a texture.
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
type V = [f32; 3];
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Off,
    Point,
    Spot,
    Area,
    Sun,
}
impl Kind {
    pub fn next(self) -> Self {
        use Kind::*;
        match self {
            Off => Point,
            Point => Spot,
            Spot => Area,
            Area => Sun,
            Sun => Off,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finish {
    pub coat: bool,
    pub transmission: bool,
    pub scatter: bool,
    pub quality: u8,
    pub anisotropic: bool,
    pub roughness: f32,
    pub metallic: f32,
    pub ao: f32,
    pub emission: f32,
    pub light: Kind,
    pub power: f32,
    pub kelvin: u16,
    pub sphere: bool,
    pub clamp: bool,
    pub opaque: bool,
}
impl Default for Finish {
    fn default() -> Self {
        Self {
            coat: false,
            transmission: false,
            scatter: false,
            quality: 1,
            anisotropic: false,
            roughness: 0.45,
            metallic: 0.,
            ao: 1.,
            emission: 0.,
            light: Kind::Off,
            power: 60.,
            kelvin: 0,
            sphere: false,
            clamp: false,
            opaque: false,
        }
    }
}
impl Finish {
    pub fn valid(self) -> bool {
        (self.kelvin == 0 || (1000..=20000).contains(&self.kelvin))
            && self.quality <= 2
            && (0.04..=1.).contains(&self.roughness)
            && (0.0..=1.).contains(&self.metallic)
            && (0.0..=1.).contains(&self.ao)
            && (0.0..=64.).contains(&self.emission)
            && (0.0..=10000.).contains(&self.power)
    }
}
pub(crate) fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn unit(v: V) -> V {
    let k = dot(v, v).max(1e-16).sqrt().recip();
    v.map(|e| e * k)
}
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
pub(crate) fn rgb(c: u32) -> V {
    [16, 8, 0].map(|s| linear(((c >> s) & 255) as f32 / 255.))
}
#[derive(Clone, Copy)]
pub(crate) struct Lamp {
    pub(crate) p: V,
    pub(crate) dir: V,
    pub(crate) color: V,
    pub(crate) kind: Kind,
    pub(crate) radius: f32,
}
impl Lamp {
    pub fn from(o: &crate::Object, origin: [f64; 3]) -> Option<Self> {
        let m = o.surface.pbr?;
        if m.light == Kind::Off {
            return None;
        }
        let (s, c) = (o.rotation as f32).to_radians().sin_cos();
        let (p, q) = (o.tilt[0] as f32).to_radians().sin_cos();
        let tint = rgb(o.surface.tint.unwrap_or(0xffffff));
        let white = temperature(m.kelvin);
        Some(Self {
            p: std::array::from_fn(|i| (o.position[i] - origin[i]) as f32),
            dir: [s * p, -q, -c * p],
            color: std::array::from_fn(|i| tint[i] * m.power * white[i]),
            kind: m.light,
            radius: o.scale[0] as f32 * 0.5,
        })
    }
}
#[derive(Clone, Copy, Default)]
pub(crate) struct Terms {
    pub mul: V,
    pub add: V,
    pub flags: u32,
}
impl Terms {
    pub fn evaluate(self, c: u32) -> u32 {
        self.evaluate_linear(rgb(c))
    }
    pub fn evaluate_linear(self, base: V) -> u32 {
        let mut result = 0;
        for (i, b) in base.into_iter().enumerate() {
            let x = (b * self.mul[i] + self.add[i]).max(0.);
            let y = x / (1. + x);
            let srgb = if y <= 0.0031308 {
                12.92 * y
            } else {
                1.055 * y.powf(1. / 2.4) - 0.055
            };
            result = (result << 8) | ((srgb * 255.).round() as u32).min(255);
        }
        result
    }
}
pub(crate) fn illuminate(
    m: Finish,
    lamps: &[Lamp],
    ev: f32,
    pos: V,
    mut n: V,
    v: V,
    sun: Sun,
) -> Terms {
    if dot(n, v) < 0. {
        n = n.map(|x| -x);
    }
    let nv = dot(n, v).max(0.001);
    let alpha = m.roughness.powi(2);
    let k = (m.roughness + 1.).powi(2) / 8.;
    let g = |cos: f32| cos / (cos * (1. - k) + k);
    let mut t = Terms {
        mul: [0.18 * m.ao + m.emission; 3],
        add: [0.; 3],
        flags: 1 + 2 * u32::from(m.clamp) + 4 * u32::from(m.opaque),
    };
    // Analytic sky / ground gradient for indirect light on conductive surfaces.
    let reflection_y = 2. * nv * n[1] - v[1];
    let sky = (0.5 + reflection_y / (0.18 + 1.6 * m.roughness)).clamp(0., 1.);
    let fresnel = (1. - nv).powi(5);
    for (i, sky_color) in [0.46, 0.65, 0.98].into_iter().enumerate() {
        let environment = sun
            .reflection
            .map_or((0.035 + sky * sky_color) * sun.sky[i], |r| r[i]);
        t.mul[i] = m.emission
            + m.ao
                * ((1. - m.metallic)
                    * sun
                        .diffuse
                        .map_or((0.12 + 0.07 * n[1]) * sun.sky[i], |v| v[i])
                    + m.metallic * environment * (1. - fresnel));
        t.add[i] = environment * fresnel * m.ao * (1. - m.roughness);
        if m.coat && sun.reflection.is_some() {
            t.add[i] += environment * 0.04 * (1. - fresnel) * m.ao;
        }
    }
    // Air to dielectric (IOR 1.5). Sample the same analytic environment
    // as reflections. This does not read the framebuffer behind the object.
    if m.transmission {
        let eta = 1. / 1.5;
        let cos_t = (1. - eta * eta * (1. - nv * nv)).max(0.).sqrt();
        let refracted_y = -eta * v[1] + (eta * nv - cos_t) * n[1];
        let blend = 0.9 * (1. - fresnel) * (1. - m.metallic);
        let sky = (0.5 + refracted_y / (0.18 + 1.6 * m.roughness)).clamp(0., 1.);
        for (i, c) in [0.46, 0.65, 0.98].into_iter().enumerate() {
            t.mul[i] += blend * ((0.035 + sky * c) * sun.sky[i] + m.emission - t.mul[i]);
        }
    }
    let mut add = |l: V, energy: V, spread: f32| {
        // Broaden each GGX lobe by the angular size of an area light cell.
        let a2 = (alpha * alpha + spread * spread).min(1.);
        let nl = dot(n, l);
        // Thin-surface wrap and warm backlight for leaves and fabric.
        if m.scatter {
            let back = (-nl).max(0.);
            let wrap = (nl + 0.35).clamp(0., 0.35);
            for (i, tint) in [1., 0.55, 0.35].into_iter().enumerate() {
                t.mul[i] += energy[i] * tint * (0.42 * back + 0.12 * wrap) * (1. - m.metallic) / PI;
            }
        }
        if nl <= 0. {
            return;
        }
        let h = unit(std::array::from_fn(|i| v[i] + l[i]));
        let nh = dot(n, h).clamp(0., 1.);
        let f = (1. - dot(v, h).clamp(0., 1.)).powi(5);
        let d = a2 / (PI * (nh * nh * (a2 - 1.) + 1.).powi(2));
        let d = if m.anisotropic {
            let t = if n[1].abs() < 0.99 {
                unit([n[2], 0., -n[0]])
            } else {
                unit([n[1], -n[0], 0.])
            };
            let ht = dot(h, t);
            let hb2 = (1. - nh * nh - ht * ht).max(0.);
            let q = ht * ht / (a2 * 4.) + 4. * hb2 / a2 + nh * nh;
            1. / (PI * a2 * q.max(1e-5).powi(2))
        } else {
            d
        };
        let spec = d * g(nv) * g(nl) / (4. * nv);
        for (i, e) in energy.into_iter().enumerate() {
            if m.coat {
                let coat = (0.0016 + spread * spread).min(1.);
                let varnish = coat / (PI * (1. - (1. - coat) * nh * nh).powi(2));
                t.add[i] +=
                    e * (0.04 + 0.96 * f) * varnish * nl / (4. * (nl + nv - nl * nv).max(0.001));
            }
            t.mul[i] += e * (1. - f) * (0.96 * (1. - m.metallic) * nl / PI + spec * m.metallic);
            t.add[i] += e * spec * (f + 0.04 * (1. - m.metallic) * (1. - f));
        }
    };
    add(sun.dir, sun.power, 0.);
    for lamp in lamps {
        if lamp.kind == Kind::Sun {
            add(lamp.dir.map(|x| -x), lamp.color, 0.);
            continue;
        }
        let samples = if lamp.kind == Kind::Area {
            [1, 4, 16][usize::from(m.quality.min(2))]
        } else {
            1
        };
        for j in 0..samples {
            let mut delta: V = std::array::from_fn(|i| lamp.p[i] - pos[i]);
            if samples == 4 {
                delta[0] += 0.5
                    * if j & 1 == 0 {
                        lamp.radius
                    } else {
                        -lamp.radius
                    };
                delta[2] += 0.5
                    * if j & 2 == 0 {
                        lamp.radius
                    } else {
                        -lamp.radius
                    };
            } else if samples == 16 {
                delta[0] += ((j % 4) as f32 - 1.5) * lamp.radius * 0.5;
                delta[2] += ((j / 4) as f32 - 1.5) * lamp.radius * 0.5;
            }
            let l = unit(delta);
            let angle = -dot(l, lamp.dir);
            let fall = match lamp.kind {
                Kind::Spot => ((angle - 0.78) / 0.15).clamp(0., 1.),
                Kind::Area => angle.max(0.),
                _ => 1.,
            };
            let attenuation = fall / (samples as f32 * dot(delta, delta).max(0.1));
            let spread = if lamp.kind == Kind::Area {
                0.65 * lamp.radius / (dot(delta, delta).max(0.1) * samples as f32).sqrt()
            } else {
                0.
            };
            add(l, lamp.color.map(|e| e * attenuation), spread);
        }
    }
    let scale = ev.exp2();
    t.mul = t.mul.map(|x| x * scale);
    t.add = t.add.map(|x| x * scale);
    t
}
pub(crate) const SPHERE_U: usize = 32;
pub(crate) const SPHERE_V: usize = 20;
pub(crate) fn sphere() -> crate::assets::Mesh {
    sphere_grid(SPHERE_U, SPHERE_V)
}
pub(crate) fn sphere_grid(cols: usize, rows: usize) -> crate::assets::Mesh {
    let mut tris = Vec::new();
    let point = |i: usize, j: usize| {
        let u = i as f32 / cols as f32;
        let v = j as f32 / rows as f32;
        // Keep duplicate UV seam and pole vertices at identical positions.
        let (s, c) = if i == cols {
            (0., 1.)
        } else {
            (u * 2. * PI).sin_cos()
        };
        let (y, r) = if j == 0 {
            (-1., 0.)
        } else if j == rows {
            (1., 0.)
        } else {
            ((v - 0.5) * PI).sin_cos()
        };
        [0.5 * r * c, 0.5 * y, 0.5 * r * s, u, v]
    };
    for i in 0..cols {
        for j in 0..rows {
            let (a, b, c, d) = (
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
            );
            if j > 0 {
                tris.push([a, c, b]);
            }
            if j + 1 < rows {
                tris.push([a, d, c]);
            }
        }
    }
    crate::assets::Mesh {
        tris,
        size: [1.; 3],
        embedded: None,
    }
}

#[test]
fn thin_surface_and_glass() {
    let eval = |m| {
        illuminate(
            m,
            &[],
            0.,
            [0.; 3],
            [0., -1., 0.],
            [0., -1., 0.],
            Sun::default(),
        )
        .mul
    };
    let plain = eval(Finish::default());
    let leaf = eval(Finish {
        scatter: true,
        ..Default::default()
    });
    let glass = eval(Finish {
        transmission: true,
        ..Default::default()
    });
    assert!(leaf[0] > plain[0] && leaf[0] > leaf[2]);
    assert!(glass[2] > glass[0] && glass[2] > plain[2]);
    assert!(
        !Finish {
            quality: 3,
            ..Default::default()
        }
        .valid()
    );
}

// Approximate black-body chromaticity from the Planckian locus in CIE xy.
// Below 1667 K blend to a deep amber endpoint. Normalize to peak linear RGB.
pub fn temperature(k: u16) -> V {
    if k == 0 {
        return [1.; 3];
    }
    let t = k.clamp(1667, 20000) as f32;
    let r = 1000. / t;
    let x = if t <= 4000. {
        0.17991 + 0.8776956 * r - 0.2343589 * r * r - 0.2661239 * r * r * r
    } else {
        0.24039 + 0.2226347 * r + 2.107038 * r * r - 3.025847 * r * r * r
    };
    let [a, b, c, d] = if t <= 2222. {
        [-1.1063814, -1.3481102, 2.1855583, -0.2021968]
    } else if t <= 4000. {
        [-0.9549476, -1.3741859, 2.09137, -0.1674887]
    } else {
        [3.081758, -5.873387, 3.75113, -0.3700148]
    };
    let y = ((a * x + b) * x + c) * x + d;
    let z = 1. - x - y;
    let rgb = [
        3.2406 * x - 1.5372 * y - 0.4986 * z,
        -0.9689 * x + 1.8758 * y + 0.0415 * z,
        0.0557 * x - 0.204 * y + 1.057 * z,
    ];
    let max = rgb.into_iter().fold(0.001, f32::max);
    let fade = ((k as f32 - 1000.) / 667.).clamp(0., 1.);
    std::array::from_fn(|i| rgb[i].max(0.) / max * fade + [1., 0.035, 0.][i] * (1. - fade))
}
#[derive(Clone, Copy)]
pub(crate) struct Sun {
    pub dir: V,
    pub power: V,
    pub sky: V,
    pub diffuse: Option<V>,
    pub reflection: Option<V>,
}
impl Default for Sun {
    fn default() -> Self {
        Self {
            dir: unit([-0.46, 0.82, 0.33]),
            power: [2.4, 2.25, 2.1],
            sky: [1.; 3],
            diffuse: None,
            reflection: None,
        }
    }
}
impl Sun {
    pub fn at(hour: Option<u8>) -> Self {
        let Some(h) = hour else {
            return Self::default();
        };
        let (s, c) = ((h as f32 - 12.) * PI / 12.).sin_cos();
        let height = c.abs().max(0.13);
        let day = c > 0.001;
        let dir = unit([if day { -s } else { s }, height, 0.34]);
        let power = if day {
            temperature((2100. + 4050. * height) as u16).map(|v| v * 2.9 * height.sqrt())
        } else {
            [0.018, 0.029, 0.067]
        };
        let sky = if day {
            [
                0.64 + 0.36 * height,
                0.34 + 0.66 * height,
                0.23 + 0.77 * height,
            ]
        } else if c.abs() < 0.001 {
            [0.42, 0.21, 0.28]
        } else {
            [0.04, 0.08, 0.2]
        };
        Self {
            dir,
            power,
            sky,
            diffuse: None,
            reflection: None,
        }
    }
    pub fn radiance(self, d: V) -> V {
        let h = d[1].clamp(-1., 1.);
        std::array::from_fn(|i| self.sky[i] * (0.085 + [0.12, 0.185, 0.29][i] * (0.5 + h * 0.5)))
    }
}

#[test]
fn temperature_and_day_cycle() {
    let warm = temperature(2400);
    let cool = temperature(10000);
    assert!(warm[0] > warm[2] && cool[2] > cool[0]);
    assert_eq!(temperature(0), [1.; 3]);
    for h in 0..24 {
        let sun = Sun::at(Some(h));
        assert!(sun.dir[1] > 0.);
        assert!(sun.power.iter().all(|v| v.is_finite() && *v >= 0.));
    }
    assert!(Sun::at(Some(9)).dir[0] > 0. && Sun::at(Some(15)).dir[0] < 0.);
    assert!(Sun::at(Some(12)).power[0] > Sun::at(Some(0)).power[0]);
}
