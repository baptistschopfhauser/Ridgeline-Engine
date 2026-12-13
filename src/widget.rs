use super::*;
type P = [f64; 2];
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn plus(a: P, b: P, k: f64) -> P {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
#[derive(Clone, Copy, Default)]
pub struct Basis {
    pub center: P,
    pub axes: [P; 3],
}
impl Basis {
    pub fn direction(self, i: usize) -> P {
        let a = self.axes[i];
        let length = norm(a);
        if length < 0.05 {
            [0., -1.]
        } else {
            [a[0] / length, a[1] / length]
        }
    }
    fn plane(self, i: usize) -> (P, P) {
        let u = self.axes[(i + 1) % 3];
        let mut v = self.axes[(i + 2) % 3];
        if cross(u, v).abs() < 0.18 {
            let d = self.direction((i + 1) % 3);
            v = [-d[1] * 0.26, d[0] * 0.26]
        }
        (u, v)
    }
    pub fn angle(self, i: usize, p: P) -> f64 {
        let (u, v) = self.plane(i);
        let a = sub(p, self.center);
        (cross(u, a) * cross(u, v).signum()).atan2(cross(a, v) * cross(u, v).signum())
    }
}
struct Stroke {
    a: P,
    b: P,
    r: f64,
    axis: usize,
    back: bool,
}
impl Stroke {
    fn distance(&self, p: P) -> f64 {
        let v = sub(self.b, self.a);
        let t = (dot(sub(p, self.a), v) / dot(v, v).max(0.0001)).clamp(0., 1.);
        norm(sub(p, plus(self.a, v, t)))
    }
}
#[derive(Default)]
pub struct Widget {
    pub basis: Basis,
    strokes: Vec<Stroke>,
}
impl Widget {
    pub fn clear(&mut self) {
        self.strokes.clear()
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let p = [x as f64, y as f64];
        if norm(sub(p, self.basis.center)) < 9. {
            return None;
        }
        self.strokes
            .iter()
            .map(|s| (s.distance(p) - s.r, s.axis))
            .filter(|(d, _)| *d < 6.)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }
    fn build(&mut self, basis: Basis, tool: Tool) {
        self.clear();
        self.basis = basis;
        let center = basis.center;
        for i in 0..3 {
            let mut line = |a, b, r, back| {
                self.strokes.push(Stroke {
                    a,
                    b,
                    r,
                    axis: i,
                    back,
                })
            };
            let dir = basis.direction(i);
            let end = plus(center, dir, 79.);
            match tool {
                Tool::Rotate => {
                    let (u, v) = basis.plane(i);
                    let point = |j: i32| {
                        let (s, c) = (j as f64 * std::f64::consts::TAU / 120.).sin_cos();
                        plus(plus(center, u, c * 73.), v, s * 73.)
                    };
                    for j in 0..120 {
                        let a = point(j);
                        let b = point(j + 1);
                        let back = a[1] < center[1];
                        line(a, b, if back { 1.15 } else { 2.1 }, back)
                    }
                }
                Tool::Move => {
                    line(plus(center, dir, 5.), end, 1.9, false);
                    for j in 0..16 {
                        let p = plus(end, dir, 12. - j as f64);
                        line(p, p, 0.7 + j as f64 * 0.36, false)
                    }
                }
                Tool::Scale => {
                    line(plus(center, dir, 5.), end, 2., false);
                    for y in -6..=6 {
                        line(
                            [end[0] - 6., end[1] + y as f64],
                            [end[0] + 6., end[1] + y as f64],
                            1.2,
                            false,
                        )
                    }
                }
            }
        }
        if tool == Tool::Move {
            for i in 0..3 {
                let u = basis.direction((i + 1) % 3);
                let v = basis.direction((i + 2) % 3);
                if cross(u, v).abs() < 0.25 {
                    continue;
                }
                for k in 20..=31 {
                    let p = plus(center, u, k as f64);
                    self.strokes.push(Stroke {
                        a: plus(p, v, 20.),
                        b: plus(p, v, 31.),
                        axis: 3 + i,
                        r: 0.85,
                        back: false,
                    });
                }
            }
        }
    }
}
fn mix(bg: u32, fg: u32, t: f64) -> u32 {
    let k = (t.clamp(0., 1.) * 256.) as u32;
    let ch = |s: u32| ((((bg >> s) & 255) * (256 - k) + ((fg >> s) & 255) * k) >> 8) << s;
    ch(16) | ch(8) | ch(0)
}
impl Studio {
    pub fn widget_image(&mut self, g: &Canvas) {
        self.widget.clear();
        if self.fly.anchor.is_some() || self.runtime.is_some() || self.inspect.is_some() {
            return;
        }
        let Some(o) = self.scene.objects.get(self.sel) else {
            return;
        };
        if o.surface.locked || o.surface.hidden {
            return;
        }
        let (w, h) = self.perf.output;
        let (s, c) = self.angle.sin_cos();
        let (p, q) = self.fly.pitch.sin_cos();
        let pivot = o.pivot_world();
        let [x, y, z] = std::array::from_fn(|i| pivot[i] - self.center[i]);
        let f = c * z - s * x;
        let den = if self.frame.perspective {
            1. - (q * f + p * y) * self.zoom / (1.25 * h as f64)
        } else {
            1.
        };
        if den <= 0.08 {
            return;
        }
        let k = self.zoom / den;
        let center = [
            self.left as f64 + w as f64 * 0.5 + (c * x + s * z) * k,
            self.top as f64 + h as f64 * 0.5 + (p * f - q * y) * k,
        ];
        let (cx, cy) = (center[0].round() as i32, center[1].round() as i32);
        let (l, t) = (self.left, self.top);
        let (r, b) = (l + w as i32, t + h as i32);
        if cx < l || cy < t || cx >= r || cy >= b {
            return;
        }
        self.widget.build(
            Basis {
                center,
                axes: if self.layout.local_axes && self.tool == Tool::Move {
                    o.axes()
                        .map(|[a, b, d]| [c * a + s * d, p * (c * d - s * a) - q * b])
                } else {
                    [[c, -p * s], [0., -q], [s, p * c]]
                },
            },
            self.tool,
        );
        let (x0, y0) = ((cx - 108).max(l), (cy - 108).max(t));
        let (x1, y1) = ((cx + 108).min(r), (cy + 108).min(b));
        let width = (x1 - x0) as usize;
        let mut buf = self.frame.region(
            &self.perf.presentation,
            ((x0 - l) as usize, (y0 - t) as usize),
            (width, (y1 - y0) as usize),
        );
        if buf.is_empty() {
            return;
        }
        let active = self
            .drag
            .as_ref()
            .and_then(|d| d.axis)
            .or_else(|| self.widget.hit(self.pointer.0, self.pointer.1));
        for pass in 0..3 {
            for stroke in &self.widget.strokes {
                let hot = active == Some(stroke.axis);
                if pass
                    != if hot {
                        2
                    } else if stroke.back {
                        0
                    } else {
                        1
                    }
                {
                    continue;
                }
                let color = if hot {
                    0xffd362
                } else {
                    [0xff545e, 0x71ed83, 0x55a5ff][stroke.axis % 3]
                };
                let radius = stroke.r + if hot { 1. } else { 0. };
                let pad = radius.ceil() as i32 + 2;
                let range = |i: usize, lo: i32, hi: i32| {
                    (lo.max(stroke.a[i].min(stroke.b[i]) as i32 - pad))
                        ..(hi.min(stroke.a[i].max(stroke.b[i]) as i32 + pad))
                };
                for y in range(1, y0, y1) {
                    for x in range(0, x0, x1) {
                        let dist = stroke.distance([x as f64, y as f64]) - radius;
                        if dist > 1.5 {
                            continue;
                        }
                        let p = &mut buf[(y - y0) as usize * width + (x - x0) as usize];
                        if dist > 0.5 {
                            if *p != color {
                                *p = mix(*p, 0x0c1018, (1.5 - dist) * 0.46)
                            }
                        } else {
                            *p = mix(*p, color, (0.65 - dist) * if pass == 0 { 0.67 } else { 1. })
                        }
                    }
                }
            }
        }
        g.image(x0, y0, width, (y1 - y0) as usize, &buf);
        if self.tool != Tool::Rotate {
            g.fill(rect(cx - 6, cy - 6, 13, 13), 0x11151c);
            g.fill(rect(cx - 4, cy - 4, 9, 9), 0xffffff)
        }
    }
}
