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
            sphere: false,
            clamp: false,
            opaque: false,
        }
    }
}
impl Finish {
    pub fn valid(self) -> bool {
        self.quality <= 2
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
fn rgb(c: u32) -> V {
    [16, 8, 0].map(|s| linear(((c >> s) & 255) as f32 / 255.))
}
#[derive(Clone, Copy)]
pub(crate) struct Lamp {
    p: V,
    dir: V,
    color: V,
    kind: Kind,
    radius: f32,
}
impl Lamp {
    pub fn from(o: &crate::Object, origin: [f64; 3]) -> Option<Self> {
        let m = o.surface.pbr?;
        if m.light == Kind::Off {
            return None;
        }
        let (s, c) = (o.rotation as f32).to_radians().sin_cos();
        let (p, q) = (o.tilt[0] as f32).to_radians().sin_cos();
        Some(Self {
            p: std::array::from_fn(|i| (o.position[i] - origin[i]) as f32),
            dir: [s * p, -q, -c * p],
            color: rgb(o.surface.tint.unwrap_or(0xffffff)).map(|v| v * m.power),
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
        let base = rgb(c);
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
    sun: f32,
) -> Terms {
    if dot(n, v) < 0. {
        n = n.map(|x| -x);
    }
    let nv = dot(n, v).max(0.001);
    let a2 = m.roughness.powi(4);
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
        let environment = 0.035 + sky * sky_color;
        t.mul[i] = m.emission
            + m.ao
                * ((1. - m.metallic) * (0.12 + 0.07 * n[1])
                    + m.metallic * environment * (1. - fresnel));
        t.add[i] = environment * fresnel * m.ao * (1. - m.roughness);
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
            t.mul[i] += blend * (0.035 + sky * c + m.emission - t.mul[i]);
        }
    }
    let mut add = |l: V, energy: V| {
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
                let varnish = 0.0016 / (PI * (1. - 0.9984 * nh * nh).powi(2));
                t.add[i] +=
                    e * (0.04 + 0.96 * f) * varnish * nl / (4. * (nl + nv - nl * nv).max(0.001));
            }
            t.mul[i] += e * (1. - f) * (0.96 * (1. - m.metallic) * nl / PI + spec * m.metallic);
            t.add[i] += e * spec * (f + 0.04 * (1. - m.metallic) * (1. - f));
        }
    };
    add(unit([-0.46, 0.82, 0.33]), [2.4, 2.25, 2.1].map(|v| v * sun));
    for lamp in lamps {
        if lamp.kind == Kind::Sun {
            add(lamp.dir.map(|x| -x), lamp.color);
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
                delta[0] += if j & 1 == 0 {
                    lamp.radius
                } else {
                    -lamp.radius
                };
                delta[2] += if j & 2 == 0 {
                    lamp.radius
                } else {
                    -lamp.radius
                };
            } else if samples == 16 {
                delta[0] += (j % 4) as f32 * (2. * lamp.radius / 3.) - lamp.radius;
                delta[2] += (j / 4) as f32 * (2. * lamp.radius / 3.) - lamp.radius;
            }
            let l = unit(delta);
            let angle = -dot(l, lamp.dir);
            let fall = match lamp.kind {
                Kind::Spot => ((angle - 0.78) / 0.15).clamp(0., 1.),
                Kind::Area => angle.max(0.),
                _ => 1.,
            };
            add(
                l,
                lamp.color
                    .map(|e| e * fall / (samples as f32 * dot(delta, delta).max(0.1))),
            );
        }
    }
    let scale = ev.exp2();
    t.mul = t.mul.map(|x| x * scale);
    t.add = t.add.map(|x| x * scale);
    t
}
pub(crate) fn sphere() -> crate::assets::Mesh {
    let mut tris = Vec::new();
    let point = |i: usize, j: usize| {
        let u = i as f32 / 32.;
        let v = j as f32 / 20.;
        let (s, c) = (u * 2. * PI).sin_cos();
        let (y, r) = ((v - 0.5) * PI).sin_cos();
        [0.5 * r * c, 0.5 * y, 0.5 * r * s, u, v]
    };
    for i in 0..32 {
        for j in 0..20 {
            let (a, b, c, d) = (
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
            );
            if j > 0 {
                tris.push([a, c, b]);
            }
            if j < 19 {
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
    let eval = |m| illuminate(m, &[], 0., [0.; 3], [0., -1., 0.], [0., -1., 0.], 1.).mul;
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
