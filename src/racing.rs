use serde::{Deserialize, Serialize};
use std::io;

pub const STEP: f64 = 1. / 120.;
const SAMPLES_PER_SEGMENT: usize = 24;
pub const DEFAULT_TRACK: &str = include_str!("../racing-track.json");

#[derive(Deserialize, Serialize, PartialEq, Debug)]
pub struct TrackConfig {
    pub laps: u8,
    pub road: f64,
    pub points: Vec<[f64; 2]>,
}

pub struct Track {
    config: TrackConfig,
    samples: Vec<[f64; 2]>,
    gates: [usize; 4],
}

impl Track {
    pub fn from_json(json: &str) -> io::Result<Self> {
        let config: TrackConfig = serde_json::from_str(json)?;
        if !(4..=64).contains(&config.points.len())
            || config.laps == 0
            || !(3. ..=30.).contains(&config.road)
            || config
                .points
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 10_000.)
        {
            return Err(io::Error::other("Ungültige Streckendaten"));
        }
        let count = config.points.len();
        let mut samples = Vec::with_capacity(count * SAMPLES_PER_SEGMENT);
        for i in 0..count {
            let [p0, p1, p2, p3] = [
                config.points[(i + count - 1) % count],
                config.points[i],
                config.points[(i + 1) % count],
                config.points[(i + 2) % count],
            ];
            for j in 0..SAMPLES_PER_SEGMENT {
                let t = j as f64 / SAMPLES_PER_SEGMENT as f64;
                samples.push(std::array::from_fn(|axis| {
                    let (a, b, c, d) = (p0[axis], p1[axis], p2[axis], p3[axis]);
                    0.5 * (2. * b
                        + (-a + c) * t
                        + (2. * a - 5. * b + 4. * c - d) * t * t
                        + (-a + 3. * b - 3. * c + d) * t * t * t)
                }));
            }
        }
        if samples
            .iter()
            .zip(samples.iter().cycle().skip(1))
            .any(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.001)
        {
            return Err(io::Error::other("Strecke enthält überlappende Punkte"));
        }
        let len = samples.len();
        Ok(Self {
            config,
            samples,
            gates: [len / 4, len / 2, len * 3 / 4, 0],
        })
    }

    pub fn config(&self) -> &TrackConfig {
        &self.config
    }

    fn sample(&self, index: usize) -> [f64; 2] {
        self.samples[index % self.samples.len()]
    }

    fn nearest(&self, x: f64, z: f64) -> Nearest {
        let mut nearest = Nearest {
            index: 0,
            distance: f64::INFINITY,
            center: [0.; 2],
        };
        for (index, &[ax, az]) in self.samples.iter().enumerate() {
            let [bx, bz] = self.sample(index + 1);
            let (dx, dz) = (bx - ax, bz - az);
            let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0., 1.);
            let center = [ax + t * dx, az + t * dz];
            let distance = (x - center[0]).powi(2) + (z - center[1]).powi(2);
            if distance < nearest.distance {
                nearest = Nearest {
                    index,
                    distance,
                    center,
                };
            }
        }
        nearest.distance = nearest.distance.sqrt();
        nearest
    }

    fn spawn(&self, index: usize) -> Car {
        let [x, z] = self.sample(index);
        let [next_x, next_z] = self.sample(index + 1);
        Car {
            x,
            z,
            yaw: (next_x - x).atan2(next_z - z),
            vx: 0.,
            vz: 0.,
            steer: 0.,
            wheel_angle: 0.,
            braking: false,
            previous: index,
        }
    }
}

struct Nearest {
    index: usize,
    distance: f64,
    center: [f64; 2],
}

#[derive(Deserialize)]
pub struct Controls {
    pub throttle: f64,
    pub steer: f64,
    pub handbrake: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Car {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub vx: f64,
    pub vz: f64,
    pub steer: f64,
    pub wheel_angle: f64,
    pub braking: bool,
    #[serde(skip)]
    previous: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Race {
    pub car: Car,
    pub active: bool,
    pub lap: u8,
    pub elapsed: f64,
    pub lap_start: f64,
    pub times: Vec<f64>,
    #[serde(skip)]
    gate: usize,
    #[serde(skip)]
    recovery: usize,
}

impl Race {
    pub fn new(track: &Track) -> Self {
        Self {
            car: track.spawn(0),
            active: true,
            lap: 1,
            elapsed: 0.,
            lap_start: 0.,
            times: Vec::new(),
            gate: 0,
            recovery: 0,
        }
    }

    pub fn recover(&mut self, track: &Track) {
        self.car = track.spawn(self.recovery);
    }

    pub fn step(&mut self, track: &Track, input: &Controls) {
        if !self.active {
            return;
        }

        let c = &mut self.car;
        let old = track.nearest(c.x, c.z);
        let on_road = old.distance <= track.config.road;
        let grip = if on_road { 1. } else { 0.52 };
        let (sin, cos) = c.yaw.sin_cos();
        let forward = c.vx * sin + c.vz * cos;
        c.steer += (input.steer.clamp(-1., 1.) - c.steer) * (1. - (-11. * STEP).exp());
        let max_steer = 0.57 / (1. + forward.abs() * 0.024);
        let turn_rate = forward * (c.steer * max_steer).tan() / 2.58;
        let grip_limit = if input.handbrake { 13. } else { 13.8 * grip } / forward.abs().max(3.);
        c.yaw = (c.yaw + turn_rate.clamp(-grip_limit, grip_limit) * STEP)
            .rem_euclid(std::f64::consts::TAU);

        let (sin, cos) = c.yaw.sin_cos();
        let mut forward = c.vx * sin + c.vz * cos;
        let mut side = c.vx * cos - c.vz * sin;
        let throttle = input.throttle.clamp(-1., 1.);
        let service_brake = throttle < 0. && forward > 0.55;
        c.braking = service_brake || input.handbrake;
        let acceleration = if service_brake {
            throttle * 25.
        } else if throttle < 0. {
            throttle * 6.
        } else {
            throttle * 16. * (1. - forward / 71.).clamp(0.28, 1.)
        };
        forward += acceleration * grip * STEP;
        if service_brake {
            forward = forward.max(0.);
        }
        let drag = if on_road { 0.13 } else { 0.91 } + if input.handbrake { 1.12 } else { 0. };
        forward = (forward * (-drag * STEP).exp()).clamp(-8., if on_road { 54. } else { 19. });
        let side_drag = if input.handbrake { 1.25 } else { 7.8 * grip };
        side *= (-side_drag * STEP).exp();
        c.vx = forward * sin + side * cos;
        c.vz = forward * cos - side * sin;
        c.wheel_angle = (c.wheel_angle + forward * STEP / 0.34).rem_euclid(std::f64::consts::TAU);

        let (x, z) = (c.x + c.vx * STEP, c.z + c.vz * STEP);
        let near = track.nearest(x, z);
        let wall = track.config.road + 4.25;
        if near.distance > wall {
            let nx = (x - near.center[0]) / near.distance;
            let nz = (z - near.center[1]) / near.distance;
            let outward = (c.vx * nx + c.vz * nz).max(0.);
            c.vx = (c.vx - 1.28 * outward * nx) * 0.87;
            c.vz = (c.vz - 1.28 * outward * nz) * 0.87;
            c.x = near.center[0] + nx * wall;
            c.z = near.center[1] + nz * wall;
        } else {
            (c.x, c.z) = (x, z);
        }

        self.elapsed += STEP;
        let near = track.nearest(c.x, c.z);
        self.progress(track, near.index, near.distance <= track.config.road + 0.7);
    }

    fn progress(&mut self, track: &Track, index: usize, within_track: bool) {
        let previous = self.car.previous;
        self.car.previous = index;
        let len = track.samples.len();
        let advance = (index + len - previous) % len;
        let ahead = (track.gates[self.gate] + len - previous) % len;
        if !within_track || !(1..=5).contains(&advance) || !(1..=advance).contains(&ahead) {
            return;
        }

        self.recovery = track.gates[self.gate];
        self.gate += 1;
        if self.gate == track.gates.len() {
            self.times.push(self.elapsed - self.lap_start);
            self.lap_start = self.elapsed;
            self.gate = 0;
            if self.lap == track.config.laps {
                self.active = false;
            } else {
                self.lap += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_three_laps_with_an_actual_driving_line() {
        let track = Track::from_json(DEFAULT_TRACK).unwrap();
        let mut race = Race::new(&track);
        for _ in 0..20_000 {
            let car = &race.car;
            let near = track.nearest(car.x, car.z);
            let [x, z] = track.sample(near.index + 6);
            let desired = (x - car.x).atan2(z - car.z);
            let delta = (desired - car.yaw).sin().atan2((desired - car.yaw).cos());
            race.step(
                &track,
                &Controls {
                    throttle: if car.vx.hypot(car.vz) > 18. { -1. } else { 1. },
                    steer: (delta * 2.6).clamp(-1., 1.),
                    handbrake: false,
                },
            );
            if !race.active {
                break;
            }
        }
        assert!(!race.active);
        assert_eq!(race.times.len(), 3);
    }

    #[test]
    fn checkpoints_reject_reverse_motion_and_off_track_entries() {
        let track = Track::from_json(DEFAULT_TRACK).unwrap();
        let mut race = Race::new(&track);
        let first = track.gates[0];
        race.car.previous = first + 1;
        race.progress(&track, first, true);
        assert_eq!(race.gate, 0);
        race.car.previous = first - 1;
        race.progress(&track, first, false);
        assert_eq!(race.gate, 0);
        race.car.previous = first - 1;
        race.progress(&track, first, true);
        assert_eq!(race.gate, 1);
        race.recover(&track);
        assert_eq!(race.car.previous, first);
    }
}
