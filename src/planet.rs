//! Modal CPU flight view. The open scene and its camera remain untouched.
use super::{Canvas, Instant, symbols::Icon};
use openworld_engine::globe::{Camera, RADIUS_M};
use std::thread::JoinHandle;

const STOPS: [(&str, f64, f64); 4] = [
    ("1   Surface", 2., 0.105),
    ("2   Cruise", 10_000., 0.26),
    ("3   Orbit", 400_000., 0.555),
    ("4   Globe", 12_000_000., std::f64::consts::FRAC_PI_2),
];
const BG: u32 = 0x101a2b;
const INK: u32 = 0xe6eefc;
const MUTED: u32 = 0xacc0da;
const MINT: u32 = 0x67e6cb;
type Size = (usize, usize);

struct Detail {
    camera: Camera,
    size: Size,
    result: JoinHandle<Vec<u32>>,
}
pub(super) struct Explorer {
    camera: Camera,
    shown: Option<(Camera, Size)>,
    changed: Instant,
    refined: bool,
    pending: Option<Detail>,
    pixels: Vec<u32>,
}
impl Default for Explorer {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            shown: None,
            changed: Instant::now(),
            refined: false,
            pending: None,
            pixels: Vec::new(),
        }
    }
}
fn range(m: f64) -> String {
    if m < 1000. {
        format!("{m:.1} m")
    } else {
        format!("{:.1} km", m * 0.001)
    }
}
fn render(camera: Camera, (w, h): Size, limit: usize) -> Vec<u32> {
    let scale = ((w * h) as f64 / limit as f64).sqrt().max(1.);
    let sw = ((w as f64 / scale).round() as usize).max(1);
    let sh = ((h as f64 / scale).round() as usize).max(1);
    let mut buffer = vec![0; sw * sh];
    camera.render(sw, &mut buffer);
    if sw == w && sh == h {
        return buffer;
    }
    let mut pixels = vec![0; w * h];
    for (y, row) in pixels.chunks_exact_mut(w).enumerate() {
        let offset = y * sh / h * sw;
        for (x, p) in row.iter_mut().enumerate() {
            *p = buffer[offset + x * sw / w]
        }
    }
    pixels
}
fn controls(w: i32, h: i32) -> [(i32, i32, u32, &'static str); 5] {
    let x = (w - 430) / 2;
    let y = h - 61;
    [
        (20, 20, 27, "Esc   Editor"),
        (x, y, 49, STOPS[0].0),
        (x + 110, y, 50, STOPS[1].0),
        (x + 220, y, 51, STOPS[2].0),
        (x + 330, y, 52, STOPS[3].0),
    ]
}
impl Explorer {
    pub fn active(&self) -> bool {
        self.shown.is_none_or(|(camera, _)| camera != self.camera)
    }
    pub fn reset(&mut self) {
        self.camera = Camera::default();
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<u32> {
        let (_, (w, h)) = self.shown?;
        controls(w as i32, h as i32)
            .iter()
            .find(|&&(a, b, _, _)| (a..a + 100).contains(&x) && (b..b + 32).contains(&y))
            .map(|&(_, _, k, _)| k)
    }
    pub fn preset(&mut self, index: u32) {
        let (_, height, pitch) = STOPS[index as usize];
        self.camera.set_altitude(height);
        self.camera.set_pitch(pitch);
    }
    pub fn look(&mut self, x: f64, y: f64) {
        self.camera.turn(x, y)
    }
    pub fn zoom(&mut self, amount: f64) {
        let previous = self.camera.altitude();
        self.camera.set_altitude(previous * amount.exp());
        // Follow the curvature during a continuous climb, preserve the
        // user's additional pitch offset wherever the pitch limits allow.
        let tilt = |h: f64| 0.105 + 1.46 * (h / 12_000_000.).min(1.).powf(0.39);
        self.look(0., tilt(self.camera.altitude()) - tilt(previous));
    }
    pub fn tick(&mut self, dt: f64, key: impl Fn(u8) -> f64) {
        let x = key(b'D') - key(b'A');
        let z = key(b'W') - key(b'S');
        let dy = key(b'E') - key(b'Q');
        if dy != 0. {
            self.zoom(dy * dt * 1.65)
        }
        let yaw = key(39) - key(37);
        let pitch = key(40) - key(38);
        if yaw != 0. || pitch != 0. {
            self.look(yaw * dt, pitch * dt)
        }
        let speed = (self.camera.altitude() * 0.54).clamp(4., 2_500_000.);
        let distance = dt * speed * (1. + 3. * key(16)) / x.hypot(z).max(1.);
        self.camera.travel(x * distance, z * distance)
    }
    #[cfg(test)]
    pub(super) fn refine_for_snapshot(&mut self, size: Size) {
        self.pixels = render(self.camera, size, 1_600_000);
        self.shown = Some((self.camera, size));
        self.refined = true;
    }
    fn update(&mut self, size: Size) {
        if self
            .pending
            .as_ref()
            .is_some_and(|job| job.result.is_finished())
        {
            let job = self.pending.take().unwrap();
            if let Ok(pixels) = job.result.join()
                && job.camera == self.camera
                && job.size == size
            {
                self.pixels = pixels;
                self.shown = Some((self.camera, size));
                self.refined = true;
            }
        }
        if self.shown != Some((self.camera, size)) {
            self.changed = Instant::now();
            self.pixels = render(self.camera, size, 56_000);
            self.shown = Some((self.camera, size));
            self.refined = false;
        } else if !self.refined
            && self.pending.is_none()
            && self.changed.elapsed().as_millis() > 145
        {
            let camera = self.camera;
            self.pending = Some(Detail {
                camera,
                size,
                result: std::thread::spawn(move || render(camera, size, 1_600_000)),
            });
        }
    }
    pub fn draw(&mut self, g: &Canvas, w: i32, h: i32, pointer: (i32, i32)) {
        if w < 500 || h < 280 {
            g.text(18, 20, INK, "Planet    /    Esc to return");
            return;
        }
        let size = (w as usize, h as usize);
        self.update(size);
        g.image(0, 0, size.0, size.1, &self.pixels);
        let [lat, lon] = self.camera.coordinates();
        let height = self.camera.altitude();
        g.soft(130, 20, 252, 32, BG);
        g.icon(141, 28, Icon::Planet, MINT, BG);
        g.strong(167, 26, INK, "Planet");
        g.text(229, 27, MUTED, "Procedural    /    1 : 1");
        if w >= 720 {
            let x = w - 271;
            g.soft(x, 20, 251, 138, BG);
            g.block(x + 12, 32, 3, 17, MINT);
            g.strong(x + 24, 31, INK, "Flight data");
            for (j, (label, value)) in [
                ("Altitude", range(height)),
                ("Horizon", range(self.camera.horizon())),
                ("Lat / Lon", format!("{lat:.4}   {lon:.4}")),
                ("Radius", range(RADIUS_M)),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 59 + j as i32 * 23;
                g.text(x + 16, y, MUTED, label);
                g.text(
                    x + 234 - g.measure(&value),
                    y,
                    if j == 0 { MINT } else { INK },
                    &value,
                );
            }
        }
        if w >= 800 {
            let hint = "WASD   Fly      Shift   Boost      RMB / arrows   Look      Q / E or scroll   Altitude      R   Reset";
            let width = g.measure(hint) + 32;
            g.soft((w - width) / 2, h - 101, width, 29, BG);
            g.text((w - width) / 2 + 16, h - 95, MUTED, hint)
        }
        let hover = self.hit(pointer.0, pointer.1);
        for (a, b, k, label) in controls(w, h) {
            let on = k != 27 && (height - STOPS[(k - 49) as usize].1).abs() < 0.01;
            let bg = if on {
                MINT
            } else if hover == Some(k) {
                0x374c69
            } else {
                BG
            };
            g.soft(a, b, 100, 32, bg);
            g.text(
                a + 50 - g.measure(label) / 2,
                b + 7,
                if on { BG } else { INK },
                label,
            );
        }
    }
}

#[test]
fn flight_is_isolated_from_editor() {
    use super::*;
    let mut a = Studio::new(Scene::default());
    a.act(Action::Demo);
    let before = (
        a.scene.clone(),
        a.center,
        a.angle,
        a.zoom,
        a.dirty,
        a.sel,
        a.history.len(),
    );
    a.act(Action::Planet);
    assert!(a.view_key(49, false));
    assert_eq!(a.planet.as_ref().unwrap().camera.altitude(), 2.);
    let origin = a.planet.as_ref().unwrap().camera.eye();
    for _ in 0..10 {
        a.planet
            .as_mut()
            .unwrap()
            .tick(0.025, |k| u8::from(k == b'W') as f64)
    }
    assert!((a.planet.as_ref().unwrap().camera.relative(origin)[1] + 1.).abs() < 1e-5);
    a.wheel(250, false);
    assert!(a.planet.as_ref().unwrap().camera.altitude() > 2.);
    a.right_press(400, 200);
    a.look(600, 180);
    a.pointer_down(400, 200, true, true, false);
    a.act(Action::Play);
    assert!(a.runtime.is_none() && a.region.is_none());
    assert!(a.view_key(27, false));
    assert!(a.planet.is_none() && a.fly.anchor.is_none());
    assert_eq!(
        before,
        (
            a.scene,
            a.center,
            a.angle,
            a.zoom,
            a.dirty,
            a.sel,
            a.history.len()
        )
    );
}

#[test]
fn detail_worker_discards_stale_pose_and_resize() {
    let mut p = Explorer::default();
    let size = (360, 196);
    p.update(size);
    assert!(!p.active());
    p.changed -= std::time::Duration::from_secs(1);
    p.update(size);
    assert!(p.pending.is_some());
    p.preset(1);
    assert!(p.active());
    let now = Instant::now();
    while !p.pending.as_ref().unwrap().result.is_finished() {
        assert!(now.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    p.update((320, 192));
    assert!(p.pending.is_none() && !p.refined);
    assert_eq!(p.pixels.len(), 320 * 192);
    p.changed -= std::time::Duration::from_secs(1);
    p.update((320, 192));
    while !p.refined {
        assert!(now.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(1));
        p.update((320, 192));
    }
    assert_eq!(p.pixels, render(p.camera, (320, 192), 1_600_000));
}
