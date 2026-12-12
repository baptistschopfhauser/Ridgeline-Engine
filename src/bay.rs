//! Meridian Bay. Coordinates in metres, road junctions every 64 m.
use crate::{Drive, STEP, Scene};
use serde::Serialize;
pub const ROUTE: [[f64; 2]; 12] = [
    [0., -48.],
    [0., -112.],
    [48., -128.],
    [112., -128.],
    [128., -80.],
    [128., -16.],
    [80., 0.],
    [64., 48.],
    [16., 64.],
    [-48., 64.],
    [-64., 16.],
    [-16., 0.],
];
pub fn scene() -> Scene {
    let mut s = Scene {
        version: 3,
        ..Default::default()
    };
    s.game.bay = true;
    s.game.spawn = [0., -4., 0.];
    s.objects.clear();
    s.road = true;
    s
}
pub fn asphalt(x: f64, z: f64) -> bool {
    ((x + 32.).rem_euclid(64.) - 32.)
        .abs()
        .min(((z + 32.).rem_euclid(64.) - 32.).abs())
        <= 7.
}
#[derive(Serialize)]
pub struct Run {
    pub gate: usize,
    pub elapsed: f64,
    pub best: Option<f64>,
    pub last: Option<f64>,
    pub laps: u32,
    pub boost: f64,
    pub thrust: bool,
    pub slide: bool,
    pub running: bool,
    pub penalty: f64,
    pub lean: f64,
    pub squat: f64,
    pub flash: f64,
}
impl Default for Run {
    fn default() -> Self {
        Self {
            gate: 0,
            elapsed: 0.,
            best: None,
            last: None,
            laps: 0,
            boost: 1.,
            thrust: false,
            slide: false,
            running: false,
            penalty: 0.,
            lean: 0.,
            squat: 0.,
            flash: 0.,
        }
    }
}
impl Run {
    pub fn target(&self) -> [f64; 2] {
        ROUTE[self.gate]
    }
    pub fn distance(&self, pos: [f64; 3]) -> f64 {
        let [x, z] = self.target();
        (x - pos[0]).hypot(z - pos[2])
    }
    pub fn update(&mut self, pos: [f64; 3], speed: f64) {
        self.flash = (self.flash - STEP).max(0.);
        self.running |= speed.abs() > 0.2;
        if !self.running {
            return;
        }
        self.elapsed += STEP;
        if self.distance(pos) < 8. {
            self.gate += 1;
            self.flash = 0.75;
            self.boost = (self.boost + 0.22).min(1.);
            if self.gate == ROUTE.len() {
                self.laps += 1;
                self.gate = 0;
                self.last = Some(self.elapsed);
                self.best = Some(self.best.unwrap_or(f64::INFINITY).min(self.elapsed));
                self.elapsed = 0.;
                self.penalty = 0.;
            }
        }
    }
}
impl Drive {
    pub fn recover_bay(&mut self) {
        let Some(run) = &mut self.run else { return };
        let [x, z] = if run.gate == 0 {
            [0., -4.]
        } else {
            ROUTE[run.gate - 1]
        };
        let [a, b] = run.target();
        self.position = [x, 0.55, z];
        self.yaw = (a - x).atan2(z - b);
        self.velocity = [0.; 2];
        self.speed = 0.;
        self.steering = 0.;
        if run.running {
            run.elapsed += 3.;
            run.penalty += 3.;
        }
        self.update_tiles();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_laps() {
        let mut r = Run::default();
        r.update([112., 0., -128.], 3.);
        assert_eq!(r.gate, 0);
        for _ in 0..2 {
            for [x, z] in ROUTE {
                assert!(asphalt(x, z));
                r.update([x, 0.55, z], 5.);
            }
        }
        assert_eq!(r.laps, 2);
        assert!(r.best.unwrap() <= r.last.unwrap());
    }
    #[test]
    fn replay_at_different_fps() {
        let mut expected = None;
        for fps in [30, 60, 144] {
            let mut r = crate::runtime::Runtime::new(&scene());
            let mut ticks = 0;
            for _ in 0..fps * 10 {
                ticks += 60;
                while ticks >= fps {
                    r.step(
                        &crate::Input {
                            throttle: if r.steps < 240 {
                                1.
                            } else if r.steps < 330 {
                                -1.
                            } else {
                                0.
                            },
                            steering: 0.,
                        },
                        0.,
                    );
                    ticks -= fps;
                }
            }
            let d = r.car.unwrap();
            assert_eq!(r.steps, 600);
            assert!(d.speed.abs() < 1.);
            let result = (d.position, d.speed, d.run.unwrap().gate);
            assert!(result.2 >= 1);
            if let Some(e) = expected {
                assert_eq!(e, result);
            }
            expected = Some(result);
        }
    }
}

#[test]
fn drive_the_circuit() {
    let mut r = crate::runtime::Runtime::new(&scene());
    let points: [[f64; 2]; 8] = [
        [0., -128.],
        [128., -128.],
        [128., 0.],
        [64., 0.],
        [64., 64.],
        [-64., 64.],
        [-64., 0.],
        [0., 0.],
    ];
    let mut index = 0;
    for _ in 0..9000 {
        let car = r.car.as_ref().unwrap();
        let [x, _, z] = car.position;
        let [u, v] = points[index];
        if (u - x).hypot(v - z) < 6. {
            index = (index + 1) % points.len();
        }
        let [u, v] = points[index];
        let diff = (u - x).atan2(z - v) - car.yaw;
        let steering = diff.sin().mul_add(1.7, 0.).clamp(-1., 1.);
        let target = if (u - x).hypot(v - z) < 19. || diff.cos() < 0.93 {
            7.
        } else {
            16.
        };
        r.step(
            &crate::Input {
                throttle: (target - car.speed).clamp(-1., 1.),
                steering,
            },
            0.,
        );
        if r.car.as_ref().unwrap().run.as_ref().unwrap().laps > 0 {
            return;
        }
    }
    let d = r.car.unwrap();
    panic!("stalled at {:?} gate {}", d.position, d.run.unwrap().gate);
}
