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
    pub path: Option<f64>,
    velocity: [f64; 3],
    views: [Option<View>; 3],
}
impl Default for Flight {
    fn default() -> Self {
        Self {
            anchor: None,
            pitch: 0.6_f64.asin(),
            speed: 18.,
            path: None,
            velocity: [0.; 3],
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
        if self.planet.is_some() {
            self.fly.anchor = Some((x, y));
            return;
        }
        if self.board.open {
            return;
        }
        if self.runtime.as_ref().and_then(|rt| rt.street()).is_some()
            && x >= self.left
            && y >= self.top
        {
            self.fly.anchor = Some((x, y));
            return;
        }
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
            self.fly.velocity = [0.; 3];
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
        if let Some(p) = &mut self.planet {
            p.look((x - a) as f64 * 0.004, (y - b) as f64 * 0.004);
            return;
        }
        if let Some(rt) = &mut self.runtime {
            if !rt.paused
                && let Some(r) = rt.street_mut()
            {
                r.look((x - a) as f64 * 0.005, (y - b) as f64 * 0.004);
            }
            return;
        }
        let old = self.forward();
        let sensitivity = [0.004, 0.002, 0.006, 0.008][self.layout.sensitivity as usize % 4];
        self.angle += (x - a) as f64 * sensitivity;
        self.fly.pitch = (self.fly.pitch + (y - b) as f64 * sensitivity).clamp(-1.54, 1.54);
        let d = self.distance();
        if self.layout.orbit {
            if self.layout.collide && self.frame.perspective {
                let next = self.forward();
                let eye = std::array::from_fn(|i| self.center[i] - d * old[i]);
                let delta = std::array::from_fn(|i| d * (old[i] - next[i]));
                let t =
                    openworld_engine::render::camera_cast(&self.scene, &self.lib, eye, delta, 0.18);
                for (v, change) in self.center.iter_mut().zip(delta) {
                    *v += (t - 1.) * change;
                }
            }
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
        if self.planet.is_some() {
            return None;
        }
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
        let (s, c) = self.angle.sin_cos();
        let f = self.forward();
        let speed = self.fly.speed * if fast { 3. } else { 1. } / len.max(1.);
        let blend = if self.layout.smooth {
            1. - (-8. * dt).exp()
        } else {
            1.
        };
        for (i, v) in [c * x, y, s * x].into_iter().enumerate() {
            self.fly.velocity[i] += blend * ((v + z * f[i]) * speed - self.fly.velocity[i]);
        }
        if self.fly.velocity.iter().all(|v| v.abs() < 1e-5) {
            return;
        }
        let delta = self.fly.velocity.map(|v| v * dt);
        let eye = std::array::from_fn(|i| self.center[i] - self.distance() * f[i]);
        let t = if self.layout.collide {
            openworld_engine::render::camera_cast(&self.scene, &self.lib, eye, delta, 0.18)
        } else {
            1.
        };
        for (v, d) in self.center.iter_mut().zip(delta) {
            *v += t * d;
        }
        self.keep_above_ground(self.perf.output.1);
        self.repaint = true;
    }
    pub(super) fn path_step(&mut self, dt: f64) {
        let Some(time) = self.fly.path else { return };
        let views: Vec<_> = self.fly.views.iter().flatten().copied().collect();
        if views.len() < 2 || views.iter().any(|v| v.perspective != views[0].perspective) {
            self.status = "Save at least two views with matching projection (Ctrl+1/2/3)".into();
            self.fly.path = None;
            return;
        }
        let phase = (time + dt) / 3.;
        let i = (phase as usize).min(views.len() - 2);
        let (a, b) = (views[i], views[i + 1]);
        let u = (phase - i as f64).min(1.);
        let t = u * u * (3. - 2. * u);
        let mix = |x: f64, y: f64| x + (y - x) * t;
        let diff = b.angle - a.angle;
        self.angle = a.angle + diff.sin().atan2(diff.cos()) * t;
        self.fly.pitch = mix(a.pitch, b.pitch);
        self.zoom = mix(a.zoom, b.zoom);
        self.center = std::array::from_fn(|k| mix(a.center[k], b.center[k]));
        self.frame.perspective = a.perspective;
        self.repaint = true;
        self.fly.path = (u < 1. || i + 2 < views.len()).then_some(time + dt);
        self.status = if self.fly.path.is_some() {
            "Camera path   Esc to stop"
        } else {
            "Camera path complete"
        }
        .into();
    }
    pub(super) fn view_key(&mut self, k: u32, ctrl: bool) -> bool {
        if let Some(p) = &mut self.planet {
            if k == 27 {
                self.planet = None;
                self.fly.anchor = None;
                self.last = std::time::Instant::now();
                self.repaint = true
            } else if matches!(k, 82 | 114) {
                p.reset();
            } else if (49..=52).contains(&k) {
                p.preset(k - 49)
            }
            return true;
        }
        if self.fly.path.is_some() && (k == 27 || (49..=51).contains(&k)) {
            self.fly.path = None;
            if k == 27 {
                self.status = "Camera path stopped".into();
                return true;
            }
        }
        if self.runtime.is_none() && self.fly.anchor.is_some() {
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

#[test]
fn smooth_camera_accelerates_and_coasts() {
    let mut a = Studio::new(super::Scene::default());
    a.layout.smooth = true;
    a.perf.output = (800, 450);
    a.flight_step(1., 0., 0., 0.02, false);
    let first = a.fly.velocity;
    a.flight_step(1., 0., 0., 0.02, false);
    let norm = |v: [f64; 3]| v[0].hypot(v[2]);
    let top = norm(a.fly.velocity);
    assert!(norm(first) > 0. && top > norm(first) && top < a.fly.speed);
    a.flight_step(0., 0., 0., 0.02, false);
    assert!(norm(a.fly.velocity) < top);
}

#[test]
fn camera_path_short_turn_and_stop() {
    let mut a = Studio::new(super::Scene::default());
    a.angle = 350f64.to_radians();
    a.center = [0.; 3];
    a.view_key(49, true);
    a.angle = 10f64.to_radians();
    a.center = [12.; 3];
    a.view_key(51, true);
    a.act(super::Action::CameraPath);
    a.path_step(1.5);
    assert_eq!(a.center, [6.; 3]);
    assert!(a.angle.cos() > 0.99999);
    a.path_step(1.5);
    assert!(a.fly.path.is_none());
    assert_eq!(a.center, [12.; 3]);
    a.act(super::Action::CameraPath);
    assert!(a.view_key(27, false));
    assert!(a.fly.path.is_none());
}

#[test]
fn orbit_clips_against_rotated_wall() {
    let mut a = Studio::new(super::Scene::default());
    a.perf.output = (800, 400);
    a.zoom = 50.;
    a.frame.perspective = true;
    a.layout.orbit = true;
    a.layout.collide = true;
    a.layout.sensitivity = 0;
    a.angle = 0.;
    a.fly.pitch = 0.;
    a.center = [0.; 3];
    a.scene.objects.truncate(1);
    let wall = &mut a.scene.objects[0];
    wall.position = [-4., 0., 5.];
    wall.scale = [0.1, 10., 30.];
    wall.rotation = 5.;
    wall.surface.collision = true;
    a.fly.anchor = Some((0, 0));
    a.look(393, 0);
    let eye = a.center[0] - a.distance() * a.forward()[0];
    assert!((-5.0..-3.0).contains(&eye), "{eye}");
}
