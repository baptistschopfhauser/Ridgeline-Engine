//! Metre-scale navigation on a spherical world. All global arithmetic stays
//! in f64. Subtract the eye before converting nearby positions to GPU floats.
mod surface;

pub const RADIUS_M: f64 = 6_371_000.;
pub const MIN_ALTITUDE_M: f64 = 2.;
pub const MAX_ALTITUDE_M: f64 = 36_000_000.;
type V = [f64; 3];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn add(a: V, b: V, t: f64) -> V {
    std::array::from_fn(|i| a[i] + t * b[i])
}
fn mul(a: V, s: f64) -> V {
    a.map(|x| x * s)
}
fn unit(a: V) -> V {
    mul(a, 1. / dot(a, a).sqrt())
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    up: V,
    north: V,
    height: f64,
    pitch: f64,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            up: [0., 0., 1.],
            north: [0., 1., 0.],
            height: 12_000_000.,
            pitch: std::f64::consts::FRAC_PI_2,
        }
    }
}
impl Camera {
    pub fn altitude(&self) -> f64 {
        self.height
    }
    pub fn set_altitude(&mut self, metres: f64) {
        if metres.is_finite() {
            self.height = metres.clamp(MIN_ALTITUDE_M, MAX_ALTITUDE_M);
        }
    }
    pub fn eye(&self) -> V {
        mul(self.up, RADIUS_M + self.height)
    }
    pub fn relative(&self, point: V) -> [f32; 3] {
        add(point, self.eye(), -1.).map(|v| v as f32)
    }
    /// Spherical latitude, longitude in degrees.
    pub fn coordinates(&self) -> [f64; 2] {
        [
            self.up[1].clamp(-1., 1.).asin().to_degrees(),
            self.up[0].atan2(self.up[2]).to_degrees(),
        ]
    }
    pub fn horizon(&self) -> f64 {
        (self.height * (2. * RADIUS_M + self.height)).sqrt()
    }
    /// Advance along the great circle and parallel transport the heading
    /// through both poles. Distances are measured on the reference sphere.
    pub fn travel(&mut self, right: f64, forward: f64) {
        let distance = right.hypot(forward);
        if distance == 0. || !distance.is_finite() {
            return;
        }
        let dir = add(
            mul(cross(self.north, self.up), right / distance),
            self.north,
            forward / distance,
        );
        let (s, c) = (distance / RADIUS_M).sin_cos();
        let delta = add(mul(dir, c - 1.), self.up, -s);
        self.north = add(self.north, delta, dot(self.north, dir));
        self.up = unit(add(mul(self.up, c), dir, s));
        self.north = unit(add(self.north, self.up, -dot(self.north, self.up)));
    }
    pub fn turn(&mut self, yaw: f64, down: f64) {
        if !yaw.is_finite() || !down.is_finite() {
            return;
        }
        let (s, c) = yaw.sin_cos();
        self.north = unit(add(mul(self.north, c), cross(self.north, self.up), s));
        self.pitch = (self.pitch + down).clamp(-1.54, std::f64::consts::FRAC_PI_2)
    }
    pub fn set_pitch(&mut self, down: f64) {
        self.turn(0., down - self.pitch)
    }
    /// Render to opaque 0xRRGGBB pixels. Width must evenly divide the buffer.
    pub fn render(&self, width: usize, pixels: &mut [u32]) {
        if width == 0 || pixels.is_empty() {
            return;
        }
        assert!(pixels.len().is_multiple_of(width));
        let height = pixels.len() / width;
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(8);
        let lines = height.div_ceil(workers);
        let (s, c) = self.pitch.sin_cos();
        let dir = add(mul(self.north, c), self.up, -s);
        let up = add(mul(self.up, c), self.north, s);
        let right = cross(self.north, self.up);
        let step = 0.96 / width.min(height) as f64;
        std::thread::scope(|scope| {
            for (index, chunk) in pixels.chunks_mut(lines * width).enumerate() {
                scope.spawn(move || {
                    for (j, row) in chunk.chunks_exact_mut(width).enumerate() {
                        let dy = (height as f64 * 0.5 - (index * lines + j) as f64 - 0.5) * step;
                        let start = add(dir, up, dy);
                        for (x, color) in row.iter_mut().enumerate() {
                            let ray = unit(add(
                                start,
                                right,
                                (x as f64 + 0.5 - width as f64 * 0.5) * step,
                            ));
                            *color = surface::shade(self, ray, step);
                        }
                    }
                });
            }
        });
    }
}
/// Rationalised nearest root. Avoid losing the surface distance to
/// cancellation when an observer looks straight down from two metres.
fn hit(height: f64, down: f64) -> Option<f64> {
    if down <= 0. {
        return None;
    }
    let b = (RADIUS_M + height) * down;
    let c = height * (height + 2. * RADIUS_M);
    let disc = b * b - c;
    if disc < 0. {
        None
    } else {
        Some(c / (b + disc.sqrt()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;
    #[test]
    fn metres_survive_orbit_and_both_poles() {
        let mut cam = Camera::default();
        for altitude in [2., 10_000., 400_000., 12_000_000., MAX_ALTITUDE_M] {
            cam.set_altitude(altitude);
            assert!((hit(altitude, 1.).unwrap() - altitude).abs() < 1e-8);
            assert!(hit(altitude, 0.).is_none());
            assert!(hit(altitude, -1.).is_none());
            let mut point = cam.eye();
            point[2] += 0.01;
            assert!((cam.relative(point)[2] - 0.01).abs() < 1e-6);
        }
        cam.set_altitude(2.);
        let start = cam.eye();
        for _ in 0..4000 {
            cam.travel(0., 2. * PI * RADIUS_M / 4000.);
            assert!(cam.coordinates().iter().all(|v| v.is_finite()));
            assert!(dot(cam.north, cam.up).abs() < 1e-12);
        }
        assert!(cam.relative(start).iter().all(|d| d.abs() < 1e-5));
        cam.travel(1., 0.);
        assert!((cam.relative(start)[0] + 1.).abs() < 1e-5);
        cam.travel(PI * RADIUS_M, 0.);
        assert!(cam.coordinates()[1] < -179.);
    }
    #[test]
    fn globe_renders_at_all_scales() {
        let mut a = [0; 160 * 90];
        let mut b = a;
        let mut cam = Camera::default();
        cam.render(160, &mut a);
        cam.render(160, &mut b);
        assert_eq!(a, b);
        for (height, angle) in [(2., 0.1), (10000., 0.25), (400000., 0.53)] {
            cam.set_altitude(height);
            cam.set_pitch(angle);
            cam.render(160, &mut b);
            assert_ne!(a, b);
            assert!(b.iter().all(|&x| x <= 0xffffff));
            assert_ne!(b[80], b[b.len() - 80]);
        }
    }
}
