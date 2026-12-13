//! Neon Courier. Runtime-only state keeps editor scenes unchanged.
use crate::{Drive, Input, STEP, Scene, WorldTile, cell};
pub fn scene() -> Scene {
    let mut s = crate::bay::scene();
    s.game.courier = true;
    s.game.spawn = [2.6, -10., 0.];
    s
}
pub const STOPS: [[f64; 2]; 6] = [
    [-1., -12.],
    [8.6, -67.],
    [61., -73.],
    [72.5, -4.],
    [56., 60.],
    [-8.5, 2.],
];
pub struct Rider {
    pub pos: [f64; 3],
    pub facing: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub zoom: f64,
    pub driving: bool,
    pub phase: f64,
    pub stride: f64,
    pub time: f64,
    pub stop: usize,
    pub jump: f64,
    pub sprint: bool,
    pub hud: bool,
    pub vertical: f64,
    pub clock: f64,
    pub message: &'static str,
    pub ttl: f64,
    manual: f64,
}
fn blocked(x: f64, z: f64, scene: &Scene) -> bool {
    let tile = WorldTile::generate([cell(x), cell(z)], 0.);
    tile.buildings
        .iter()
        .any(|b| (x - b.position[0]).abs() < 6.32 && (z - b.position[2]).abs() < 7.32)
        || scene.objects.iter().any(|o| {
            let (s, c) = o.rotation.to_radians().sin_cos();
            let (a, b) = (x - o.position[0], z - o.position[2]);
            let size = o.collision_size();
            o.surface.collision
                && o.position[1] - size[1] * 0.5 < 1.85
                && o.position[1] + size[1] * 0.5 > 0.
                && (a * c + b * s).abs() < size[0] * 0.5 + 0.32
                && (b * c - a * s).abs() < size[2] * 0.5 + 0.32
        })
}
impl Rider {
    pub fn preview(spawn: [f64; 3]) -> Drive {
        let mut car = Drive::new(0.);
        car.position = [spawn[0], 0.55, spawn[1]];
        car.yaw = spawn[2].to_radians();
        car.run = Some(Default::default());
        car.rider = Some(Self::new(&car));
        car
    }
    pub fn new(car: &Drive) -> Self {
        let [x, _, z] = car.position;
        Self {
            pos: [x - 2.6, 0., z + 5.],
            facing: car.yaw,
            yaw: car.yaw,
            pitch: 0.165,
            zoom: 1.,
            driving: false,
            phase: 0.,
            stride: 0.,
            time: 0.,
            stop: 0,
            jump: 0.,
            sprint: false,
            hud: true,
            vertical: 0.,
            clock: 0.,
            message: "",
            ttl: 0.,
            manual: 0.,
        }
    }
    pub fn target(&self) -> [f64; 2] {
        STOPS[self.stop % STOPS.len()]
    }
    pub fn distance(&self, car: &Drive) -> f64 {
        (self.pos[0] - car.position[0]).hypot(self.pos[2] - car.position[2])
    }
    pub fn look(&mut self, dx: f64, dy: f64) {
        self.yaw += dx;
        self.pitch = (self.pitch + dy).clamp(-0.15, 1.32);
        self.manual = 2.;
    }
    fn say(&mut self, text: &'static str) {
        self.message = text;
        self.ttl = 2.;
    }
    fn interact(&mut self, car: &mut Drive, scene: &Scene) {
        if self.driving {
            if car.speed.abs() > 2. {
                self.say("Brake before getting out");
                return;
            }
            let (s, c) = car.yaw.sin_cos();
            for side in [-2., 2.] {
                let x = car.position[0] + side * c;
                let z = car.position[2] + side * s;
                if !blocked(x, z, scene) {
                    self.pos = [x, 0., z];
                    self.facing = car.yaw;
                    self.driving = false;
                    car.velocity = [0.; 2];
                    car.speed = 0.;
                    self.say("On foot");
                    return;
                }
            }
            self.say("Both doors blocked");
        } else if self.distance(car) < 3.6 && self.pos[1] == 0. {
            self.driving = true;
            self.yaw = car.yaw;
            self.pitch = 0.2;
            self.say("Coupe   /   Shift boost   E handbrake");
        } else {
            self.say("Move closer to the orange coupe");
        }
    }
    pub fn camera(&self, car: &Drive, scene: &Scene) -> ([f64; 3], f64, f64, f64) {
        let mut pos = if self.driving { car.position } else { self.pos };
        pos[1] += if self.driving { 1.15 } else { 1.18 };
        let (s, c) = self.yaw.sin_cos();
        let (p, q) = self.pitch.sin_cos();
        let mut dist = self.zoom * if self.driving { 10.5 } else { 5.1 };
        if p < 0. {
            dist = dist.min((pos[1] - 0.25) / -p);
        }
        let delta = [-s * q * dist, p * dist, c * q * dist];
        if let Some((_, t)) = scene.cast_boxes(pos, delta, 0.2, None) {
            dist *= t;
        }
        for i in 1..=48 {
            let d = dist * i as f64 / 48.;
            let x = pos[0] - s * q * d;
            let z = pos[2] + c * q * d;
            let tile = WorldTile::generate([cell(x), cell(z)], 0.);
            if tile.buildings.iter().any(|b| {
                pos[1] + p * d < b.size[1] + 1.6
                    && (x - b.position[0]).abs() < 6.3
                    && (z - b.position[2]).abs() < 7.3
            }) {
                dist = dist * (i - 1) as f64 / 48.;
                break;
            }
        }
        (pos, self.yaw, self.pitch, dist.max(0.35))
    }
    pub(crate) fn tick(&mut self, car: &Drive, scene: &Scene, input: &Input, orbit: f64) {
        self.time += STEP;
        self.ttl -= STEP;
        self.manual -= STEP;
        if self.stop > 0 {
            self.clock += STEP;
        }
        if self.driving {
            if self.manual <= 0. && car.speed.abs() > 0.5 {
                let d = car.yaw - self.yaw;
                self.yaw += d.sin().atan2(d.cos()) * STEP * 5.;
            }
            self.pos = car.position;
        } else {
            if orbit != 0. || self.vertical != 0. {
                self.look(orbit * STEP * 2.5, self.vertical * STEP * 1.6);
            }
            let (s, c) = self.yaw.sin_cos();
            let len = input.steering.hypot(input.throttle).max(1.);
            let x = (input.steering * c + input.throttle * s) / len;
            let z = (input.steering * s - input.throttle * c) / len;
            let step = STEP * if self.sprint { 8.4 } else { 4.3 };
            let old = self.pos;
            for (i, v) in [(0, x), (2, z)] {
                let mut next = self.pos;
                next[i] += step * v;
                let a = next[0] - car.position[0];
                let b = next[2] - car.position[2];
                let (sn, cs) = car.yaw.sin_cos();
                if (a * cs + b * sn).abs() < 1.4 && (b * cs - a * sn).abs() < 2.45 {
                    continue;
                }
                if !blocked(next[0], next[2], scene) {
                    self.pos = next;
                }
            }
            let travel = (old[0] - self.pos[0]).hypot(old[2] - self.pos[2]);
            if travel > 0. {
                let d = x.atan2(-z) - self.facing;
                self.facing += d.sin().atan2(d.cos()) * 0.24;
            }
            self.stride += (if travel > 0. { 1. } else { 0. } - self.stride) * 0.22;
            self.phase += travel * 2.45;
            self.jump -= STEP * 18.;
            self.pos[1] = (self.pos[1] + self.jump * STEP).max(0.);
            if self.pos[1] == 0. {
                self.jump = 0.;
            }
            let [u, v] = self.target();
            if (self.pos[0] - u).hypot(self.pos[2] - v) < 1.9 {
                self.stop += 1;
                self.say(if self.stop == 1 {
                    "Parcel collected   /   Find your coupe"
                } else {
                    "Delivered   + $250"
                });
            }
        }
    }
}
impl crate::runtime::Runtime {
    pub fn street(&self) -> Option<&Rider> {
        self.car.as_ref()?.rider.as_ref()
    }
    pub fn street_mut(&mut self) -> Option<&mut Rider> {
        self.car.as_mut()?.rider.as_mut()
    }
}
impl Drive {
    pub fn interact(&mut self, scene: &Scene) {
        if let Some(mut r) = self.rider.take() {
            r.interact(self, scene);
            self.rider = Some(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Runtime;
    #[test]
    fn courier_delivery() {
        let mut rt = Runtime::new(&scene());
        let input = |steering, throttle| Input { steering, throttle };
        rt.interact();
        assert!(!rt.street().unwrap().driving);
        for _ in 0..80 {
            rt.step(&input(0., 1.), 0.);
        }
        assert_eq!(rt.street().unwrap().stop, 1);
        rt.interact();
        assert!(rt.street().unwrap().driving);
        for _ in 0..60 {
            rt.step(&input(0., 1.), 0.);
        }
        rt.interact();
        assert!(rt.street().unwrap().driving);
        for _ in 0..600 {
            let car = rt.car.as_ref().unwrap();
            let remaining = 67. + car.position[2];
            if remaining < 1. && car.speed.abs() < 1. {
                break;
            }
            let gas = if remaining < car.speed.powi(2) / 44. + 0.7 {
                -1.
            } else {
                1.
            };
            rt.step(&input(0., gas), 0.);
        }
        assert!((rt.car.as_ref().unwrap().position[2] + 67.).abs() < 1.5);
        rt.interact();
        assert!(!rt.street().unwrap().driving);
        for _ in 0..45 {
            rt.step(&input(0., 1.), 0.);
        }
        for _ in 0..110 {
            rt.step(&input(1., 0.), 0.);
        }
        for _ in 0..45 {
            rt.step(&input(0., -1.), 0.);
        }
        assert_eq!(rt.street().unwrap().stop, 2);
    }
    #[test]
    fn orbit_jump_and_wall() {
        let mut rt = Runtime::new(&scene());
        let r = rt.street_mut().unwrap();
        r.look(std::f64::consts::FRAC_PI_2, 0.);
        r.jump = 6.;
        for _ in 0..20 {
            rt.step(
                &Input {
                    throttle: 1.,
                    steering: 0.,
                },
                0.,
            );
        }
        assert!(rt.street().unwrap().pos[1] > 0.8 && rt.street().unwrap().pos[0] > 1.);
        for _ in 0..40 {
            rt.step(&Input::default(), 0.);
        }
        assert_eq!(rt.street().unwrap().pos[1], 0.);
        let r = rt.street_mut().unwrap();
        r.pos = [8., 0., 18.];
        r.yaw = -std::f64::consts::FRAC_PI_2;
        let car = rt.car.as_ref().unwrap();
        assert!(rt.street().unwrap().camera(car, rt.scene()).3 < 2.);
        assert!(blocked(16., 18., rt.scene()));
    }
}
