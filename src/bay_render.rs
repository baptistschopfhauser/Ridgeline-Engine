use super::*;
use std::sync::LazyLock;
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let f = t.clamp(0., 1.);
    let mut out = 0;
    for k in [0, 8, 16] {
        let x = ((a >> k) & 255) as f32;
        let y = ((b >> k) & 255) as f32;
        out |= ((x + (y - x) * f) as u32) << k;
    }
    out
}
static GLASS: LazyLock<Texture> = LazyLock::new(|| {
    let mut rgb = vec![];
    for y in 0..128 {
        for x in 0..64 {
            let lit = ((x / 8) * 17 + (y / 7) * 13 + (x / 8) * (y / 7)) % 11;
            rgb.push(
                0xff000000
                    | if x % 8 < 2 || y % 7 < 2 {
                        0x344260
                    } else if lit < 3 {
                        0xffbc79
                    } else if lit == 6 {
                        0x7de3e1
                    } else {
                        0x50648a
                    },
            );
        }
    }
    Texture { rgb, w: 64, h: 128 }
});
impl Frame {
    pub(super) fn boulevard(&mut self, cam: &Camera) {
        let (w, h) = (self.w, self.h);
        let (p, q) = cam.tilt;
        let d = if cam.inv > 0. { 1. / cam.inv } else { 40. };
        let focal = cam.k * d;
        let eye = cam.origin[1] as f32 + p * d;
        let (ox, oz) = (
            (cam.origin[0].rem_euclid(64.)) as f32,
            cam.origin[2].rem_euclid(64.) as f32,
        );
        let sun = w as f32 * 0.68 + cam.s * w as f32 * 0.68;
        let horizon = h as f32 * 0.5 - p * focal / q.max(0.01);
        let rad = h as f32 * 0.095;
        for y in 0..h {
            let v = (y as f32 + 0.5 - h as f32 * 0.5) / focal;
            let down = p + q * v;
            let row = &mut self.rgb[y * w..(y + 1) * w];
            if cam.inv > 0. && (down <= 0. || eye / down > 180.) {
                let t = (y as f32 / horizon.max(1.)).clamp(0., 1.);
                let sky = if t < 0.6 {
                    mix(0x314379, 0xe68b99, t / 0.6)
                } else {
                    mix(0xe68b99, 0xffcb89, (t - 0.6) / 0.4)
                };
                for (x, pixel) in row.iter_mut().enumerate() {
                    let a = (x as f32 - sun) / rad;
                    let b = (y as f32 - horizon) / rad + 0.87;
                    let ridge = ((x as f32 + cam.s * 180.) * 0.015).sin() * 0.32
                        + ((x as f32) * 0.041).sin() * 0.13;
                    *pixel = if b > 0.56 + ridge {
                        0x865f83
                    } else if a * a + b * b < 1. && (b < 0.15 || y % 7 > 1) {
                        0xffedb5
                    } else {
                        sky
                    };
                }
                continue;
            }
            let (f, step, depth) = if cam.inv > 0. {
                let t = eye / down;
                (q * (d - t) + p * v * t, t / focal, (d - t) * d / t)
            } else {
                let f = (v * d - q * cam.origin[1] as f32) / p.max(0.01);
                (f, 1. / cam.k, q * f - p * cam.origin[1] as f32)
            };
            self.depth[y * w..(y + 1) * w].fill(depth);
            let mut x = ox - cam.s * f - w as f32 * 0.5 * cam.c * step;
            let mut z = oz + cam.c * f - w as f32 * 0.5 * cam.s * step;
            for pixel in row {
                let u = x - 64. * (x / 64.).round();
                let v = z - 64. * (z / 64.).round();
                let (a, b) = if u.abs() < v.abs() {
                    (u.abs(), v.abs())
                } else {
                    (v.abs(), u.abs())
                };
                *pixel = if a > 10. {
                    0x30675c
                } else if a > 7.5 {
                    0x837f8c
                } else if a > 7. {
                    if (b as i32 / 2) % 2 == 0 {
                        0xf66c52
                    } else {
                        0xffdca9
                    }
                } else if b < 7. {
                    0x373c51
                } else if b < 9.5 && (a * 1.6).fract() < 0.52 {
                    0xb3abb0
                } else if a > 6.66 {
                    0xe4d4bb
                } else if a < 0.21 && a > 0.06 {
                    0xffaf52
                } else if (a - 3.45).abs() < 0.077 && b % 6. < 2.8 {
                    0xc3baba
                } else if a > 5.9 {
                    0x484557
                } else {
                    0x34394e
                };
                x += cam.c * step;
                z += cam.s * step;
            }
        }
    }
    pub(super) fn city(&mut self, cam: &Camera, drive: Option<&Drive>) {
        let [cx, _, cz] = cam.origin;
        let car_pose = self.drive_pose;
        let mut cube = |pos, size, angle, color, tilt, glass| {
            self.draw(
                cam,
                pos,
                size,
                angle,
                &CUBE,
                Material {
                    color,
                    tilt,
                    texture: if glass { Some(&*GLASS) } else { None },
                    uv: [1., 1.],
                    ..Default::default()
                },
            );
        };
        let (ix, iz) = (crate::cell(cx), crate::cell(cz));
        for i in ix - 2..=ix + 2 {
            for j in iz - 2..=iz + 2 {
                let tile = crate::WorldTile::generate([i, j], 0.);
                let seed = (i * 17 + j * 31).rem_euclid(8);
                for b in &tile.buildings {
                    let [x, y, z] = b.position;
                    if (x - cx).hypot(z - cz) > 135. {
                        continue;
                    }
                    cube(b.position, b.size, 0., 0x7488bb, [0.; 2], true);
                    cube(
                        [x, 2. * y, z],
                        [12.35, 0.42, 14.35],
                        0.,
                        if seed % 2 == 0 { 0x57ffef } else { 0xff876b },
                        [0.; 2],
                        false,
                    );
                    cube(
                        [x, 2. * y + 0.75, z],
                        [7., 1.5, 9.],
                        0.,
                        0x495379,
                        [0.; 2],
                        false,
                    );
                }
                let (x, z) = (i as f64 * 64., j as f64 * 64.);
                for (u, v) in [
                    (11., 31.),
                    (53., 18.),
                    (53., 33.),
                    (11., 52.),
                    (30., 53.),
                    (36., 11.),
                ] {
                    let (x, z) = (x + u, z + v);
                    if (x - cx).hypot(z - cz) > 81. {
                        continue;
                    }
                    cube([x, 2., z], [0.35, 4., 0.35], 0., 0x674a50, [0.; 2], false);
                    for a in 0..4 {
                        let yaw = a as f64 * std::f64::consts::FRAC_PI_2 + seed as f64;
                        cube(
                            [x + yaw.cos() * 1.14, 4., z + yaw.sin() * 1.14],
                            [2.65, 0.29, 1.05],
                            yaw,
                            if a % 2 == 0 { 0x3fc99c } else { 0x239687 },
                            [0., -13.],
                            false,
                        );
                    }
                }
            }
        }
        let gate = drive.and_then(|d| d.run.as_ref()).map_or(0, |r| r.gate);
        for (i, &[x, z]) in crate::bay::ROUTE.iter().enumerate() {
            if (x - cx).hypot(z - cz) > 116. {
                continue;
            }
            let vertical = x.rem_euclid(64.) == 0.;
            let color = if i == gate { 0x42ffdf } else { 0x8d80d6 };
            for sign in [-1., 1.] {
                let (u, v) = if vertical {
                    (x + sign * 7., z)
                } else {
                    (x, z + sign * 7.)
                };
                cube([u, 2.7, v], [0.45, 5.4, 0.45], 0., color, [0.; 2], false);
            }
            let yaw = if vertical {
                0.
            } else {
                std::f64::consts::FRAC_PI_2
            };
            cube([x, 5.5, z], [14.5, 0.56, 0.5], yaw, color, [0.; 2], false);
            if i == gate {
                cube(
                    [x, 6.45, z],
                    [1.2, 1.2, 0.7],
                    yaw,
                    0xffcc48,
                    [0., 45.],
                    false,
                );
            }
        }
        let Some(d) = drive else { return };
        let ([x, y, z], yaw) = car_pose.unwrap_or((d.position, d.yaw));
        let Some(run) = d.run.as_ref() else { return };
        let (s, c) = yaw.sin_cos();
        let mut part = |a: f64, b: f64, e: f64, size, color, body: bool| {
            cube(
                [x + a * c - e * s, y + b, z + a * s + e * c],
                size,
                yaw,
                color,
                if body {
                    [run.squat, -run.lean]
                } else {
                    [0.; 2]
                },
                false,
            );
        };
        for a in [-0.95, 0.95] {
            for e in [-1.25, 1.25] {
                part(a, -0.19, e, [0.34, 0.7, 0.77], 0x141526, false);
            }
        }
        part(0., -0.15, 0., [2.04, 0.33, 4.24], 0x202136, true);
        part(0., 0.12, 0., [2.1, 0.47, 4.2], 0xff4326, true);
        part(0., 0.49, 0.05, [1.78, 0.45, 2.10], 0x18283f, true);
        for i in 0..5 {
            let f = i as f64 / 5.;
            part(
                0.,
                0.39 + 0.29 * f,
                1.39 - 0.32 * f,
                [1.76 - 0.1 * f, 0.10, 0.68],
                0x293950,
                true,
            );
        }
        part(0., 0.11, 2.105, [2.06, 0.29, 0.045], 0x271f2d, true);
        part(0., 0.74, 0.02, [1.7, 0.12, 2.15], 0xff6532, true);
        for a in [-0.2, 0.2] {
            part(a, 0.815, 0.02, [0.22, 0.025, 2.14], 0xffe6ad, true);
        }
        for a in [-0.72, 0.72] {
            part(a, 0.16, 2.16, [0.54, 0.17, 0.07], 0xff2354, true);
            part(a, 0.46, 1.77, [0.11, 0.41, 0.16], 0x252237, true);
            part(
                a,
                -0.24,
                2.16,
                [
                    0.28,
                    0.17,
                    if run.thrust && run.boost > 0. {
                        1.25
                    } else {
                        0.15
                    },
                ],
                if run.thrust && run.boost > 0. {
                    0x58fdfa
                } else {
                    0x161624
                },
                false,
            );
        }
        part(0., 0.67, 1.8, [2.28, 0.10, 0.41], 0x252136, true);
        part(0., 0.05, 2.16, [0.57, 0.17, 0.05], 0xffdf98, true);
    }
}
