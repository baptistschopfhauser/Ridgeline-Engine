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
        if let Some(r) = drive.and_then(|d| d.rider.as_ref()) {
            // Sidewalk activity is local to the visible district.
            for i in ix - 1..=ix + 1 {
                for j in iz - 1..=iz + 1 {
                    for side in [-1., 1.] {
                        let x = i as f64 * 64. + side * 8.6;
                        for offset in [13., 50.] {
                            let z = j as f64 * 64. + offset;
                            if (x - cx).hypot(z - cz) > 68. {
                                continue;
                            }
                            let neon = if side > 0. { 0xff7c61 } else { 0x55ffe2 };
                            cube([x, 2.4, z], [0.12, 4.8, 0.12], 0., 0x273148, [0.; 2], false);
                            cube(
                                [x - side * 0.82, 4.8, z],
                                [1.84, 0.15, 0.28],
                                0.,
                                0x39475e,
                                [0.; 2],
                                false,
                            );
                            cube(
                                [x - side * 1.35, 4.69, z],
                                [0.8, 0.1, 0.25],
                                0.,
                                0xffefa1,
                                [0.; 2],
                                false,
                            );
                            cube([x, 3.55, z], [0.15, 1.56, 0.17], 0., neon, [0.; 2], false);
                            cube(
                                [x + side * 0.48, 3.55, z],
                                [0.82, 1.41, 0.13],
                                0.,
                                neon,
                                [0.; 2],
                                false,
                            );
                            for k in -1..=1 {
                                cube(
                                    [x + side * 0.48, 3.55 + k as f64 * 0.25, z],
                                    [0.58, 0.11, 0.15],
                                    0.,
                                    0x252938,
                                    [0., -27.],
                                    false,
                                );
                            }
                        }
                        let phase = r.time * 0.082 + i as f64 + j as f64 * 2. + side * 0.85;
                        let z = j as f64 * 64. + 32. + phase.sin() * 19.;
                        if (x - cx).hypot(z - cz) > 45. {
                            continue;
                        }
                        let color = if side > 0. { 0xffad43 } else { 0xbc76ea };
                        cube([x, 1.13, z], [0.45, 0.65, 0.27], 0., color, [0.; 2], false);
                        cube(
                            [x, 1.62, z],
                            [0.32, 0.34, 0.31],
                            0.,
                            0xc48062,
                            [0.; 2],
                            false,
                        );
                        cube(
                            [x, 1.79, z],
                            [0.35, 0.15, 0.35],
                            0.,
                            0x282337,
                            [0.; 2],
                            false,
                        );
                        for k in [-1., 1.] {
                            let swing = 24. * k * (r.time * 6. + side).sin();
                            cube(
                                [x + k * 0.11, 0.44, z],
                                [0.16, 0.86, 0.21],
                                0.,
                                0x212640,
                                [swing, 0.],
                                false,
                            );
                            cube(
                                [x + k * 0.31, 1.11, z],
                                [0.14, 0.59, 0.17],
                                0.,
                                color,
                                [-swing, 0.],
                                false,
                            );
                        }
                    }
                }
            }
            let [tx, tz] = r.target();
            let pulse = 0.13 * (r.time * 3.).sin();
            for j in 0..16 {
                let a = j as f64 * std::f64::consts::TAU / 16.;
                cube(
                    [tx + 1.65 * a.sin(), 0.05, tz - 1.65 * a.cos()],
                    [0.59, 0.07, 0.13],
                    a,
                    0x52ffdb,
                    [0.; 2],
                    false,
                );
            }
            cube(
                [tx, 1.35 + pulse, tz],
                [0.52; 3],
                r.time,
                0x4effce,
                [0., 45.],
                false,
            );
            cube(
                [tx, 2.14 + pulse, tz],
                [0.27; 3],
                -r.time,
                0xffdb65,
                [0., 45.],
                false,
            );
            for j in 0..5 {
                cube(
                    [tx, 3. + j as f64 * 0.68 + pulse, tz],
                    [0.07, 0.49, 0.07],
                    0.,
                    0x51ffe0,
                    [0.; 2],
                    false,
                );
            }
            if !r.driving {
                let [x, y, z] = r.pos;
                let (sn, cs) = r.facing.sin_cos();
                let bob = r.stride * r.phase.sin().abs() * 0.052 + (r.time * 3.).sin() * 0.009;
                let mut body = |u: f64, v: f64, w: f64, size, color, tilt| {
                    cube(
                        [x + cs * u - sn * w, y + v + bob, z + sn * u + cs * w],
                        size,
                        r.facing,
                        color,
                        [tilt, 0.],
                        false,
                    );
                };
                let navy = 0x20243d;
                let teal = 0x12b9ae;
                let skin = 0xac624a;
                let coral = 0xff6237;
                body(0., 0.88, 0., [0.43, 0.23, 0.3], navy, 0.);
                body(0., 1.21, 0., [0.51, 0.55, 0.31], teal, 0.);
                body(0., 1.47, 0.08, [0.46, 0.14, 0.39], 0x207780, 0.);
                body(0., 1.55, 0., [0.19, 0.23, 0.2], skin, 0.);
                body(0., 1.73, -0.02, [0.32, 0.35, 0.31], skin, 0.);
                body(0., 1.79, -0.18, [0.34, 0.09, 0.045], 0x192132, 0.);
                body(0., 1.82, 0.09, [0.34, 0.22, 0.15], 0x242034, 0.);
                body(0., 1.94, 0., [0.38, 0.13, 0.37], coral, 0.);
                body(0., 1.9, -0.19, [0.36, 0.045, 0.21], 0xff9563, 0.);
                body(0., 1.19, 0.232, [0.42, 0.48, 0.23], navy, 0.);
                body(0., 1.19, 0.32, [0.365, 0.422, 0.11], coral, 0.);
                body(0., 1.25, 0.385, [0.37, 0.05, 0.018], 0xffdf91, 0.);
                body(0., 1.11, 0.385, [0.19, 0.11, 0.025], navy, 0.);
                for side in [-1., 1.] {
                    let swing = if y > 0.02 {
                        side * 0.52
                    } else {
                        side * r.phase.sin() * r.stride * 0.62
                    };
                    let (s, c) = swing.sin_cos();
                    let knee = 0.89 - 0.4 * c;
                    let shin = swing - 0.55 * r.stride * (r.phase.cos() * side).max(0.);
                    let (a, b) = shin.sin_cos();
                    body(
                        side * 0.12,
                        0.89 - 0.2 * c,
                        -0.2 * s,
                        [0.207, 0.44, 0.265],
                        0x313755,
                        swing.to_degrees(),
                    );
                    body(
                        side * 0.12,
                        knee - 0.2 * b,
                        -0.4 * s - 0.2 * a,
                        [0.17, 0.42, 0.205],
                        navy,
                        shin.to_degrees(),
                    );
                    let foot = knee - 0.4 * b;
                    let offset = -0.4 * s - 0.4 * a - 0.055;
                    body(side * 0.12, foot, offset, [0.2, 0.15, 0.345], 0xfff0cc, 0.);
                    body(
                        side * 0.12,
                        foot + 0.035,
                        offset,
                        [0.205, 0.065, 0.35],
                        coral,
                        0.,
                    );
                    body(
                        side * 0.335,
                        1.39 - 0.18 * c,
                        0.18 * s,
                        [0.17, 0.4, 0.235],
                        teal,
                        -swing.to_degrees(),
                    );
                    let arm = 0.34 - swing;
                    body(
                        side * 0.335,
                        1.39 - 0.36 * c - 0.145 * arm.cos(),
                        0.36 * s - 0.145 * arm.sin(),
                        [0.14, 0.32, 0.155],
                        skin,
                        arm.to_degrees(),
                    );
                    body(
                        side * 0.335,
                        1.39 - 0.36 * c - 0.3 * arm.cos(),
                        0.36 * s - 0.3 * arm.sin(),
                        [0.145, 0.15, 0.165],
                        navy,
                        0.,
                    );
                }
            }
        } else {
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
