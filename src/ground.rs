use super::{Camera, Frame, shade};
impl Frame {
    fn span(&mut self, y: usize, x0: f32, x1: f32, color: Option<u32>) {
        let start = (x0.min(x1) as usize).min(self.w);
        let end = (x0.max(x1) as usize).min(self.w);
        let row = &mut self.rgb[y * self.w + start..y * self.w + end];
        if let Some(c) = color {
            row.fill(c)
        } else {
            for px in row {
                *px = shade(*px, 174)
            }
        }
    }
    fn ground_quad(&mut self, cam: &Camera, points: [[f32; 5]; 4], color: Option<u32>) {
        let mut buf = [[0.; 5]; 6];
        let n = cam.clip(&points, &mut buf);
        if n < 3 {
            return;
        }
        let p = &mut buf[..n];
        for v in p.iter_mut() {
            *v = cam.screen(*v, self.w, self.h)
        }
        let low = p.iter().map(|q| q[1] as usize).min().unwrap();
        let high = p
            .iter()
            .map(|q| q[1].ceil() as usize)
            .max()
            .unwrap()
            .min(self.h);
        for y in low..high {
            let scan = y as f32 + 0.5;
            let (mut l, mut r) = (f32::MAX, f32::MIN);
            for j in 0..n {
                let [x0, y0, ..] = p[j];
                let [x1, y1, ..] = p[(j + 1) % n];
                if (scan < y0) != (scan < y1) {
                    let x = x0 + (x1 - x0) * (scan - y0) / (y1 - y0);
                    l = l.min(x);
                    r = r.max(x)
                }
            }
            if l < r {
                self.span(y, l, r, color)
            }
        }
    }
    fn line(&mut self, cam: &Camera, a: [f32; 5], b: [f32; 5], color: u32) {
        let mut buf = [[0.; 5]; 6];
        let n = cam.clip(&[a, b], &mut buf);
        if n < 2 {
            return;
        }
        let b = cam.screen(
            if a[2] * cam.inv > 0.92 {
                buf[n - 1]
            } else {
                buf[1]
            },
            self.w,
            self.h,
        );
        let a = cam.screen(buf[0], self.w, self.h);
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let n = dx.abs().max(dy.abs()).ceil() as i32;
        if n == 0 {
            return;
        }
        let (sx, sy) = (dx / n as f32, dy / n as f32);
        for i in 0..=n {
            let x = (a[0] + i as f32 * sx) as i32;
            let y = (a[1] + i as f32 * sy) as i32;
            if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
                self.rgb[y as usize * self.w + x as usize] = color
            }
        }
    }
    // A horizontal plane intersects every ray in one scanline at the same
    // camera depth. Solve once per row, then walk in world space across it.
    fn perspective_floor(&mut self, cam: &Camera, road: Option<f64>) {
        let [cx, cy, cz] = cam.origin;
        let (p, q) = (cam.tilt.0 as f64, cam.tilt.1 as f64);
        let (s, c) = (cam.s as f64, cam.c as f64);
        let d = 1. / cam.inv as f64;
        let focal = d * cam.k as f64;
        let eye = cy + p * d;
        for (i, row) in self.rgb.chunks_mut(self.w).enumerate() {
            let v = (i as f64 + 0.5 - self.h as f64 * 0.5) / focal;
            let down = p + q * v;
            if down <= 0. {
                let t = (-down * 2.).min(1.);
                let channel =
                    |a: f64, b: f64, i: usize| ((a + (b - a) * t) * self.sun.sky[i] as f64) as u32;
                row.fill(
                    (channel(184., 49., 0) << 16)
                        | (channel(208., 86., 1) << 8)
                        | channel(216., 132., 2),
                );
                continue;
            }
            let t = eye / down;
            let Some(rx) = road else { continue };
            let depth = (d - t) * d / t;
            self.depth[i * self.w..(i + 1) * self.w].fill(depth as f32);
            let f = q * (d - t) + p * v * t;
            let step = t / focal;
            let x0 = cx - rx - s * f;
            let z0 = cz + c * f;
            let dx = c * step;
            let mid = (self.w as f64 - 1.) * 0.5;
            // The road edges project to contiguous spans. Only the dashed
            // middle stripe needs a per-pixel longitudinal coordinate.
            let span = |a: f64, b: f64| -> std::ops::Range<usize> {
                if dx.abs() < 1e-10 {
                    return if (a..b).contains(&x0) {
                        0..self.w
                    } else if x0 >= b {
                        self.w..self.w
                    } else {
                        0..0
                    };
                }
                let l = mid + (a - x0) / dx;
                let r = mid + (b - x0) / dx;
                (l.min(r).ceil() as usize).min(self.w)..(l.max(r).ceil() as usize).min(self.w)
            };
            let road = span(-5.4, 5.4);
            if road.is_empty() {
                continue;
            }
            let asphalt = span(-5., 5.);
            row[road.start..asphalt.start].fill(0x697778);
            row[asphalt.end..road.end].fill(0x697778);
            row[asphalt].fill(0x36404b);
            for edge in [-4.7, 4.7] {
                row[span(edge - 0.085, edge + 0.085)].fill(0xe3e5db);
            }
            for j in span(-0.09, 0.09) {
                let u = (j as f64 - mid) * step;
                if (z0 + s * u).rem_euclid(6.) < 3. {
                    row[j] = 0xf1d890;
                }
            }
        }
    }
    pub(super) fn floor(&mut self, cam: &Camera, road: Option<f64>) {
        let [cx, cy, cz] = cam.origin;
        let (w, h) = (self.w, self.h);
        let project = |x: f32, z: f32| cam.vertex([x, -(cy as f32), z], [0.; 2]);
        let extent = (w + h) as f32 / cam.k + 2.;
        let step = if cam.k < 6. { 16.0 } else { 4.0 };
        let n = (extent / step).ceil() as i32;
        let anchor_x = (cx.rem_euclid(step as f64)) as f32;
        let anchor_z = (cz.rem_euclid(step as f64)) as f32;
        self.rgb
            .fill(if road.is_some() { 0x344c47 } else { 0x25303f });
        if cam.inv > 0. && w > 0 && cy + cam.tilt.0 as f64 / cam.inv as f64 > 0. {
            self.perspective_floor(cam, road);
            if road.is_some() {
                return;
            }
        }
        if let Some(center) = road {
            let x = (center - cx) as f32;
            let mut strip = |left: f32, right: f32, start: f32, end: f32, color: u32| {
                self.ground_quad(
                    cam,
                    [
                        project(x + left, start),
                        project(x + right, start),
                        project(x + right, end),
                        project(x + left, end),
                    ],
                    Some(color),
                )
            };
            strip(-5.4, 5.4, -extent, extent, 0x697778);
            strip(-5., 5., -extent, extent, 0x36404b);
            for offset in [-4.7, 4.7] {
                strip(offset - 0.085, offset + 0.085, -extent, extent, 0xe3e5db)
            }
            let n = (extent / 6.).ceil() as i32;
            for i in -n..=n {
                let z = i as f32 * 6. - cz.rem_euclid(6.) as f32;
                strip(-0.09, 0.09, z, z + 3., 0xf1d890)
            }
        } else {
            for i in -n..=n {
                let x = i as f32 * step - anchor_x;
                let z = i as f32 * step - anchor_z;
                self.line(
                    cam,
                    project(x, -extent),
                    project(x, extent),
                    if (cx + x as f64).abs() < 0.001 {
                        0x407688
                    } else {
                        0x374555
                    },
                );
                self.line(
                    cam,
                    project(-extent, z),
                    project(extent, z),
                    if (cz + z as f64).abs() < 0.001 {
                        0x864861
                    } else {
                        0x374555
                    },
                );
            }
        }
    }
    pub(super) fn sphere_shadow(&mut self, cam: &Camera, pos: [f64; 3], scale: [f64; 3]) {
        let [x, y, z] = pos;
        if y < 0. || y > scale[1] * 3. {
            return;
        }
        let p = cam.vertex(
            [
                (x - cam.origin[0] + y * 0.36) as f32,
                -(cam.origin[1] as f32),
                (z - cam.origin[2] - y * 0.24) as f32,
            ],
            [0.; 2],
        );
        let denom = 1. - p[2] * cam.inv;
        if denom <= 0.08 {
            return;
        }
        let [cx, cy, ..] = cam.screen(p, self.w, self.h);
        let rx = (cam.k * scale[0].max(scale[2]) as f32 * 0.63 / denom).max(0.1);
        let ry = rx * cam.tilt.0.abs().max(0.13);
        let strength = (0.84 / (1. + (y / scale[1]) as f32)).clamp(0., 0.8);
        let xs = ((cx - rx) as usize).min(self.w)..((cx + rx).ceil() as usize).min(self.w);
        let ys = ((cy - ry) as usize).min(self.h)..((cy + ry).ceil() as usize).min(self.h);
        let cost = xs.len() * ys.len();
        if cost > self.budget {
            return;
        }
        self.budget -= cost;
        for row in ys {
            let v = (row as f32 - cy) / ry;
            for col in xs.clone() {
                let u = (col as f32 - cx) / rx;
                let fall = (1. - u * u - v * v).max(0.);
                let at = row * self.w + col;
                self.rgb[at] = shade(self.rgb[at], (256. * (1. - strength * fall)) as u32);
            }
        }
    }
    pub(super) fn contact(&mut self, cam: &Camera, pos: [f64; 3], size: [f64; 3], angle: f64) {
        let (s, c) = angle.sin_cos();
        let [x, y, z] = pos;
        let [w, h, d] = size;
        if y + h * 0.5 < 0. {
            return;
        }
        let p = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(i, j)| {
            cam.vertex(
                [
                    (x - cam.origin[0] + i * w * c - j * d * s + h * 0.21) as f32,
                    -(cam.origin[1] as f32),
                    (z - cam.origin[2] + j * d * c + i * w * s - h * 0.16) as f32,
                ],
                [0.; 2],
            )
        });
        self.ground_quad(cam, p, None);
    }
}

#[test]
fn road_reaches_horizon_from_both_directions() {
    for c in [1., -1.] {
        let cam = Camera {
            origin: [0., 1.2, 12500.],
            s: 0.,
            c,
            k: 100.,
            inv: 0.1,
            tilt: (0., 1.),
        };
        let mut frame = Frame::editor();
        frame.reset(800, 800);
        frame.floor(&cam, Some(0.));
        for y in 400..800 {
            assert!(matches!(
                frame.rgb[y * 800 + 400],
                0x36404b | 0xf1d890 | 0xe3e5db | 0x697778
            ));
            assert!(frame.depth[y * 800 + 400].is_finite());
        }
        assert_eq!(frame.depth[399 * 800 + 400], f32::NEG_INFINITY);
    }
}

#[test]
fn side_on_road_edges_are_safe() {
    for x in [-5.5, -5.2, 0., 5.2, 5.5] {
        let cam = Camera {
            origin: [x, 1.2, 0.],
            s: 1.,
            c: 0.,
            k: 100.,
            inv: 0.1,
            tilt: (0., 1.),
        };
        let mut f = Frame::editor();
        f.reset(800, 800);
        f.floor(&cam, Some(0.));
        assert!(f.depth[650 * 800 + 400].is_finite());
    }
}
