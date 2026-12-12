use super::Studio;

#[derive(Clone, Copy)]
struct View {
    center: [f64; 3],
    angle: f64,
    pitch: f64,
    zoom: f64,
    perspective: bool,
}
pub(super) struct Flight {
    pub anchor: Option<(i32, i32)>,
    pub pitch: f64,
    pub speed: f64,
    views: [Option<View>; 3],
}
impl Default for Flight {
    fn default() -> Self {
        Self {
            anchor: None,
            pitch: 0.6_f64.asin(),
            speed: 18.,
            views: [None; 3],
        }
    }
}
impl Studio {
    pub(super) fn camera_spawn(&self) -> [f64; 3] {
        let f = self.forward();
        let d = self.distance();
        [
            self.center[0] - d * f[0],
            self.center[2] - d * f[2],
            self.angle.to_degrees().rem_euclid(360.),
        ]
    }
    fn forward(&self) -> [f64; 3] {
        let (s, c) = self.angle.sin_cos();
        let (p, q) = self.fly.pitch.sin_cos();
        [s * q, -p, -c * q]
    }
    fn distance(&self) -> f64 {
        1.25 * self.perf.output.1 as f64 / self.zoom
    }
    pub(super) fn keep_above_ground(&mut self, height: usize) {
        if self.frame.perspective {
            // center is the look target. Clamp the eye, not the target.
            let min_y = 1.2 - self.fly.pitch.sin() * 1.25 * height as f64 / self.zoom;
            if self.center[1] < min_y {
                self.center[1] = min_y;
                self.repaint = true;
            }
        }
    }
    pub(super) fn right_press(&mut self, x: i32, y: i32) {
        let (w, h) = self.perf.output;
        if self.runtime.is_none()
            && self.inspect.is_none()
            && self.drag.is_none()
            && (self.left..self.left + w as i32).contains(&x)
            && (self.top..self.top + h as i32).contains(&y)
            && !self
                .buttons
                .iter()
                .any(|(r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
        {
            self.field = None;
            self.fly.anchor = Some((x, y));
            self.frame.perspective = true;
            let old = self.distance();
            self.zoom = (h as f64 * 0.2).clamp(2., 100.);
            let shift = self.distance() - old;
            let f = self.forward();
            for (p, f) in self.center.iter_mut().zip(f) {
                *p += shift * f;
            }
            self.repaint = true;
        } else {
            self.context(x, y)
        }
    }
    pub(super) fn look(&mut self, x: i32, y: i32) {
        let Some((a, b)) = self.fly.anchor else {
            return;
        };
        if (a, b) == (x, y) {
            return;
        }
        self.fly.anchor = Some((x, y));
        let old = self.forward();
        let sensitivity = [0.004, 0.002, 0.006, 0.008][self.layout.sensitivity as usize % 4];
        self.angle += (x - a) as f64 * sensitivity;
        self.fly.pitch = (self.fly.pitch + (y - b) as f64 * sensitivity).clamp(-1.54, 1.54);
        let d = self.distance();
        if self.layout.orbit {
            self.repaint = true;
            return;
        }
        let next = self.forward();
        for i in 0..3 {
            self.center[i] += d * (next[i] - old[i]);
        }
        self.repaint = true;
    }
    pub(super) fn wrap_pointer(&mut self) -> Option<(i32, i32)> {
        let (x, y) = self.fly.anchor?;
        let (w, h) = self.perf.output;
        let mid = (self.left + w as i32 / 2, self.top + h as i32 / 2);
        if (x - mid.0).abs() > w as i32 / 2 - 12 || (y - mid.1).abs() > h as i32 / 2 - 12 {
            self.fly.anchor = Some(mid);
            Some(mid)
        } else {
            None
        }
    }
    pub(super) fn flight_step(&mut self, x: f64, z: f64, y: f64, dt: f64, fast: bool) {
        let len = (x * x + y * y + z * z).sqrt();
        if len == 0. {
            return;
        }
        let (s, c) = self.angle.sin_cos();
        let scale = self.fly.speed * dt * if fast { 3. } else { 1. } / len;
        let f = self.forward();
        for (i, v) in [c * x, y, s * x].into_iter().enumerate() {
            self.center[i] += scale * (v + z * f[i]);
        }
        self.keep_above_ground(self.perf.output.1);
        self.repaint = true;
    }
    pub(super) fn view_key(&mut self, k: u32, ctrl: bool) -> bool {
        if self.fly.anchor.is_some() {
            if k == 27 {
                self.fly.anchor = None;
            }
            return true;
        }
        if !(49..=51).contains(&k)
            || self.runtime.is_some()
            || self.inspect.is_some()
            || self.drag.is_some()
            || self.field.is_some()
        {
            return false;
        }
        let i = (k - 49) as usize;
        if ctrl {
            self.fly.views[i] = Some(View {
                center: self.center,
                angle: self.angle,
                pitch: self.fly.pitch,
                zoom: self.zoom,
                perspective: self.frame.perspective,
            });
            self.status = format!("View {} saved", i + 1);
        } else if let Some(v) = self.fly.views[i] {
            self.center = v.center;
            self.angle = v.angle;
            self.fly.pitch = v.pitch;
            self.zoom = v.zoom;
            self.frame.perspective = v.perspective;
            self.repaint = true;
            self.status = format!("View {} restored", i + 1);
        } else {
            self.status = format!("Ctrl + {} to save this view", i + 1);
        }
        true
    }
}

#[test]
fn flight_preserves_eye_and_scene() {
    let mut a = Studio::new(super::Scene::default());
    a.perf.output = (800, 500);
    let original = a.scene.clone();
    let start = a.center;
    let eye = |a: &Studio| -> [f64; 3] {
        std::array::from_fn(|i| a.center[i] - a.distance() * a.forward()[i])
    };
    let before = eye(&a);
    assert!(a.view_key(49, true));
    a.right_press(a.left + 200, a.top + 200);
    assert!(a.fly.anchor.is_some());
    a.look(400, 200);
    for (v, w) in eye(&a).into_iter().zip(before) {
        assert!((v - w).abs() < 1e-8);
    }
    assert!(a.view_key(87, false));
    a.flight_step(1., 1., 0., 1., true);
    assert!(
        (eye(&a)
            .into_iter()
            .zip(before)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f64>()
            .sqrt()
            - 54.)
            .abs()
            < 1e-7
    );
    a.fly.anchor = None;
    assert!(a.view_key(49, false));
    assert_eq!(a.center, start);
    assert_eq!(a.scene, original);
}

#[test]
fn diving_stops_at_eye_clearance() {
    let mut a = Studio::new(super::Scene::default());
    a.perf.output = (800, 500);
    for pitch in [-1.4, 0., 1.4] {
        a.fly.pitch = pitch;
        a.flight_step(0., 0., -1., 10., true);
        assert!((a.center[1] + a.distance() * pitch.sin() - 1.2).abs() < 1e-8);
    }
}
