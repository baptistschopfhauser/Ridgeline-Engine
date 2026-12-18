//! Bounded local specular captures for spherical PBR receivers. Each cube
//! is prefiltered for its receiver and stored with the diffuse bake.
use super::*;

pub(super) const LIMIT: usize = 4;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::render) struct Capture {
    center: [f64; 3],
    roughness: f32,
    side: usize,
    // Six (side+2) squared images, with a one-texel border across each seam.
    pixels: Vec<u32>,
}
fn encode(color: V) -> u32 {
    let mut packed = 0;
    for c in color {
        packed = (packed << 10) | ((c.clamp(0., 16.).sqrt() * 255.75).round() as u32);
    }
    packed
}
fn decode(word: u32) -> V {
    [20, 10, 0].map(|i| (((word >> i) & 1023) as f32 / 255.75).powi(2))
}
fn direction(face: usize, u: f32, v: f32) -> V {
    let a = face / 2;
    let mut d = [0.; 3];
    d[a] = if face.is_multiple_of(2) { -1. } else { 1. };
    d[(a + 1) % 3] = u;
    d[(a + 2) % 3] = v;
    unit(d)
}
impl Capture {
    pub(super) fn valid(&self) -> bool {
        matches!(self.side, 16 | 32)
            && self.pixels.len() == 6 * (self.side + 2).pow(2)
            && self.center.iter().all(|v| v.abs() <= 1e9)
            && (0.04..=1.).contains(&self.roughness)
    }
    pub(super) fn bytes(&self) -> usize {
        self.pixels.capacity() * size_of::<u32>()
    }
    pub(in crate::render) fn applies(&self, o: &crate::Object) -> bool {
        o.position == self.center
            && o.surface.pbr.is_some_and(|m| {
                m.sphere && (m.metallic > 0. || m.coat) && m.roughness == self.roughness
            })
    }
    pub(in crate::render) fn sample(&self, n: V, eye: V) -> V {
        let d = sub(scale(n, 2. * dot(n, eye)), eye);
        let mut a = 0;
        for i in [1, 2] {
            if d[i].abs() > d[a].abs() {
                a = i;
            }
        }
        let face = 2 * a + usize::from(d[a] > 0.);
        let inv = d[a].abs().max(1e-10).recip();
        let uv = |j: usize| (d[j % 3] * inv + 1.) * (0.5 * self.side as f32) + 0.5;
        let (u, v) = (uv(a + 1), uv(a + 2));
        let stride = self.side + 2;
        let i = (face * stride + v as usize) * stride + u as usize;
        let row = |i: usize| {
            add(
                scale(decode(self.pixels[i]), 1. - u.fract()),
                scale(decode(self.pixels[i + 1]), u.fract()),
            )
        };
        add(
            scale(row(i), 1. - v.fract()),
            scale(row(i + stride), v.fract()),
        )
    }
}

fn radiance(world: &World, volume: &Volume, origin: V, d: V, owner: u32) -> V {
    let Some((t, f)) = world.hit(origin, d, f32::INFINITY, owner) else {
        return world.sun.radiance(d);
    };
    let p = add(origin, scale(d, t));
    let n = f.normal(p, d);
    let p = add(p, scale(n, 0.002));
    let incident = add(volume.sample(p, n), world.direct(p, n, &mut 0));
    mul(f.color, add([f.emission; 3], scale(incident, 1. - f.metal)))
}

pub(super) fn capture(
    world: &World,
    volume: &Volume,
    scene: &Scene,
    editor: bool,
    bake: bool,
) -> Captures {
    let mut result = std::collections::BTreeMap::new();
    let side = if bake { 32 } else { 16 };
    for o in &scene.objects {
        if result.len() >= LIMIT {
            break;
        }
        let Some(m) = o.surface.pbr else { continue };
        if (editor && o.surface.hidden)
            || !m.sphere
            || (m.metallic == 0. && !m.coat)
            || o.behavior != crate::runtime::Behavior::Static
        {
            continue;
        }
        let origin = relative(o.position, world.base);
        let roughness = m.roughness;
        let mut pixels = Vec::with_capacity(6 * (side + 2) * (side + 2));
        // Sample an apron of directions on every face so the separable blur
        // and the bilinear footprint both see through the cube boundary.
        let radius = ((roughness * roughness * side as f32 * 0.5).round() as usize).clamp(1, 5);
        let stride = side + 2 + 2 * radius;
        let mut raw = vec![[0.; 3]; stride * stride];
        let mut temp = raw.clone();
        let uv = |i: usize| 2. * (i as f32 - radius as f32 - 0.5) / side as f32 - 1.;
        let kernel: Vec<_> = (0..=2 * radius)
            .map(|i| (radius + 1 - i.abs_diff(radius)) as f32 / ((radius + 1).pow(2) as f32))
            .collect();
        for face in 0..6 {
            for (i, color) in raw.iter_mut().enumerate() {
                *color = radiance(
                    world,
                    volume,
                    origin,
                    direction(face, uv(i % stride), uv(i / stride)),
                    o.id,
                );
            }
            for y in 0..stride {
                for x in 0..side + 2 {
                    temp[y * stride + x] =
                        kernel.iter().enumerate().fold([0.; 3], |sum, (k, &w)| {
                            add(sum, scale(raw[y * stride + x + k], w))
                        });
                }
            }
            for y in 0..side + 2 {
                for x in 0..side + 2 {
                    let sum = kernel.iter().enumerate().fold([0.; 3], |sum, (k, &w)| {
                        add(sum, scale(temp[(y + k) * stride + x], w))
                    });
                    pixels.push(encode(sum));
                }
            }
        }
        result.insert(
            o.id,
            Capture {
                center: o.position,
                roughness,
                side,
                pixels,
            },
        );
    }
    std::sync::Arc::new(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn angular_capture_sees_emission_and_excludes_its_owner() {
        let mut s = Scene {
            version: 3,
            ..Default::default()
        };
        s.objects.truncate(2);
        let o = &mut s.objects[0];
        o.position = [0.; 3];
        o.scale = [1.; 3];
        let m = o.surface.pbr.get_or_insert_default();
        m.sphere = true;
        m.metallic = 0.9;
        let wall = &mut s.objects[1];
        wall.position = [0., 0., 4.];
        wall.scale = [4., 4., 0.1];
        wall.surface.tint = Some(0xff0000);
        wall.surface.pbr.get_or_insert_default().emission = 3.;
        let w = World::build(&s, &Library::default(), true).unwrap();
        let volume = w.solve(&s, true, 8).unwrap();
        assert_eq!(volume.reflections.len(), 1);
        let cube = &volume.reflections[&s.objects[0].id];
        let eye = [0., 0., 1.];
        let front = cube.sample(eye, eye);
        assert!(front[0] > 2.5 && front[1] < 0.01 && front[2] < 0.01);
        assert!(cube.sample([0., 1., 0.], eye)[0] < 1.);
        for face in 0..6 {
            for k in [-1., 1.] {
                let d = direction(face, k, 1.);
                assert!(cube.sample(d, d).iter().all(|v| v.is_finite()));
            }
        }
        assert!(cube.applies(&s.objects[0]));
        s.objects[0].position[0] = 1.;
        assert!(!cube.applies(&s.objects[0]));
        let mut json = serde_json::to_value(volume).unwrap();
        let mut old = json.clone();
        old.as_object_mut().unwrap().remove("reflections");
        let legacy: Volume = serde_json::from_value(old).unwrap();
        assert!(legacy.valid() && legacy.reflections.is_empty());
        json["reflections"][s.objects[0].id.to_string()]["side"] = serde_json::json!(3);
        assert!(!serde_json::from_value::<Volume>(json).unwrap().valid());
    }
}
