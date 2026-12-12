//! Fixed-step play state. The saved scene is only a template.
use super::{Drive, Input, STEP, Scene};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize, Serialize)]
pub enum Behavior {
    #[default]
    Static,
    Spin,
    Hover,
    Pickup,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize, Serialize)]
pub struct Game {
    #[serde(default)]
    pub exposure: f32,
    #[serde(default)]
    pub free_camera: bool,
    #[serde(default)]
    pub spawn: [f64; 3], // x, z, yaw in degrees
}
use ridgeline_kernel::{Hierarchy, Phase, Plugin, Schedule};
fn animate(scene: &mut Scene, time: f64) {
    for o in &mut scene.objects {
        match o.behavior {
            Behavior::Static => (),
            Behavior::Spin | Behavior::Pickup => {
                o.rotation = (o.rotation + o.rate * STEP).rem_euclid(360.)
            }
            Behavior::Hover => {
                let omega = o.rate.to_radians();
                o.position[1] += 0.6 * ((time * omega).sin() - ((time - STEP) * omega).sin());
            }
        }
    }
}
pub struct Runtime {
    systems: Schedule<Scene>,
    graph: Hierarchy,
    local: Option<Scene>,
    bind: Vec<([f64; 3], f64)>,
    pub events: Vec<u32>,
    scene: Scene,
    index: super::collision::Index,
    pub car: Option<Drive>,
    pub camera: [f64; 3],
    pub yaw: f64,
    pub paused: bool,
    pub steps: u64,
    previous: Option<([f64; 3], f64)>,
    pub collected: usize,
    pub total: usize,
    pub finish: Option<f64>,
}
impl Runtime {
    pub fn new(source: &Scene) -> Self {
        Self::at(source, source.game.spawn)
    }
    pub fn at(source: &Scene, spawn: [f64; 3]) -> Self {
        let mut scene = source.clone();
        let [x, z, yaw] = spawn;
        let yaw = yaw.to_radians();
        let car = if scene.game.free_camera {
            None
        } else {
            let mut d = Drive::new(0.);
            d.position = [x, 0.55, z];
            d.yaw = yaw;
            d.update_tiles();
            Some(d)
        };
        let mut total = 0;
        for o in &mut scene.objects {
            if o.behavior == Behavior::Pickup {
                o.surface.collision = false;
                total += 1;
            }
        }
        let mut systems = Schedule::default();
        systems
            .install(Plugin {
                name: "behavior",
                api: 1,
                requires: &[],
                phase: Phase::Fixed,
                update: animate,
            })
            .unwrap();
        let graph =
            Hierarchy::build(scene.objects.iter().map(|o| (o.id, o.parent))).unwrap_or_default();
        Self {
            local: (!graph.order.is_empty()).then(|| scene.clone()),
            bind: scene
                .objects
                .iter()
                .map(|o| (o.position, o.rotation))
                .collect(),
            systems,
            graph,
            events: vec![],
            index: super::collision::Index::new(&scene),
            scene,
            car,
            camera: [x, 2., z],
            yaw,
            paused: false,
            steps: 0,
            previous: None,
            collected: 0,
            total,
            finish: None,
        }
    }
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
    pub fn seconds(&self) -> f64 {
        self.steps as f64 * STEP
    }
    fn pose(&self) -> ([f64; 3], f64) {
        self.car
            .as_ref()
            .map_or((self.camera, self.yaw), |c| (c.position, c.yaw))
    }
    pub fn display_pose(&self, alpha: f64) -> ([f64; 3], f64) {
        let (end, yaw) = self.pose();
        let Some((start, angle)) = self.previous.filter(|_| !self.paused) else {
            return (end, yaw);
        };
        let t = alpha.clamp(0., 1.);
        let delta = yaw - angle;
        (
            std::array::from_fn(|i| start[i] + (end[i] - start[i]) * t),
            angle + delta.sin().atan2(delta.cos()) * t,
        )
    }
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.previous = None;
    }
    pub fn step(&mut self, controls: &Input, orbit: f64) {
        self.previous = Some(self.pose());
        self.steps += 1;
        self.events.clear();
        let time = self.seconds();
        let local = self.local.as_mut().unwrap_or(&mut self.scene);
        self.systems.run(Phase::Fixed, local, time);
        if let Some(local) = &self.local {
            for (dst, src) in self.scene.objects.iter_mut().zip(&local.objects) {
                dst.position = src.position;
                dst.rotation = src.rotation;
            }
            for &(child, parent) in &self.graph.order {
                let p = &self.scene.objects[parent];
                let (base, yaw) = self.bind[parent];
                let turn = p.rotation - yaw;
                let (sn, cs) = turn.to_radians().sin_cos();
                let [x, y, z] = local.objects[child].position;
                let pos = [
                    p.position[0] + (x - base[0]) * cs - (z - base[2]) * sn,
                    p.position[1] + y - base[1],
                    p.position[2] + (x - base[0]) * sn + (z - base[2]) * cs,
                ];
                let c = &mut self.scene.objects[child];
                c.position = pos;
                c.rotation += turn;
            }
            self.index = super::collision::Index::new(&self.scene);
        }
        let pos = if let Some(car) = &mut self.car {
            car.step_indexed(controls, &self.scene, Some(&self.index));
            car.position
        } else {
            self.yaw = (self.yaw + orbit * STEP * 1.7).rem_euclid(std::f64::consts::TAU);
            let (s, c) = self.yaw.sin_cos();
            let scale = 12. * STEP / controls.steering.hypot(controls.throttle).max(1.);
            self.camera[0] += (controls.steering * c + controls.throttle * s) * scale;
            self.camera[2] += (controls.steering * s - controls.throttle * c) * scale;
            self.camera
        };
        if self.collected < self.total {
            let old = self.collected;
            self.scene.objects.retain(|o| {
                if o.behavior != Behavior::Pickup {
                    return true;
                }
                let dx = pos[0] - o.position[0];
                let dz = pos[2] - o.position[2];
                let hit = dx.hypot(dz) <= 1. + o.scale[0].max(o.scale[2]) * 0.5
                    && (pos[1] - o.position[1]).abs() <= 1.5 + o.scale[1] * 0.5;
                if hit {
                    self.events.push(o.id);
                    self.collected += 1
                }
                !hit
            });
            if old != self.collected {
                if let Some(local) = &mut self.local {
                    let mut i = 0;
                    self.bind.retain(|_| {
                        let keep = !self.events.contains(&local.objects[i].id);
                        i += 1;
                        keep
                    });
                    local.objects.retain(|o| !self.events.contains(&o.id));
                    self.graph = Hierarchy::build(local.objects.iter().map(|o| (o.id, o.parent)))
                        .unwrap_or_default();
                }
                self.index = super::collision::Index::new(&self.scene)
            }
            if self.collected == self.total {
                self.finish = Some(time)
            }
        }
    }
    pub fn hud(&self) -> String {
        let mut s = if let Some(d) = &self.car {
            format!("{:.0} km/h", d.speed.abs() * 3.6)
        } else {
            "Free camera".into()
        };
        if self.total > 0 {
            s += &format!(
                "    {} / {}   {:.2} s",
                self.collected,
                self.total,
                self.finish.unwrap_or_else(|| self.seconds())
            )
        }
        if self.finish.is_some() {
            s += "   Complete"
        }
        if self.paused {
            s += "   Paused"
        }
        s
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pickups_do_not_mutate_source() {
        let mut scene = Scene::default();
        scene.objects.truncate(1);
        let o = &mut scene.objects[0];
        o.behavior = Behavior::Pickup;
        o.position = [0., 0.55, 0.];
        let mut r = Runtime::new(&scene);
        r.step(
            &Input {
                steering: 0.,
                throttle: 0.,
            },
            0.,
        );
        assert_eq!(r.collected, 1);
        assert_eq!(r.finish, Some(STEP));
        assert!(r.scene.objects.is_empty());
        assert!(scene.objects[0].surface.collision);
    }
    #[test]
    fn free_camera_and_behaviors() {
        let mut scene = Scene::default();
        scene.game.free_camera = true;
        scene.objects[0].behavior = Behavior::Spin;
        scene.objects[1].behavior = Behavior::Hover;
        let mut r = Runtime::new(&scene);
        for _ in 0..60 {
            r.step(
                &Input {
                    steering: 0.,
                    throttle: 1.,
                },
                0.,
            )
        }
        assert!(r.car.is_none());
        assert!((r.camera[2] + 12.).abs() < 1e-8);
        assert!((r.scene.objects[0].rotation - 90.).abs() < 1e-8);
        assert!((r.scene.objects[1].position[1] - 3.6).abs() < 1e-8);
    }
}

#[test]
fn interpolated_motion_wraps_and_pauses() {
    let mut rt = Runtime::new(&Scene::default());
    rt.previous = Some(([0., 0., 0.], 359_f64.to_radians()));
    let car = rt.car.as_mut().unwrap();
    car.position = [4., 0., 0.];
    car.yaw = 1_f64.to_radians();
    let (p, a) = rt.display_pose(0.5);
    assert_eq!(p, [2., 0., 0.]);
    assert!(a.sin().abs() < 1e-8);
    rt.toggle_pause();
    assert_eq!(rt.display_pose(0.), rt.pose());
}

#[test]
fn hierarchy_migration_and_repeated_play() {
    let mut scene = Scene::default();
    let original = scene.clone();
    scene.migrate(2).unwrap();
    scene.migrate(1).unwrap();
    assert_eq!(scene, original);
    scene.migrate(2).unwrap();
    scene.objects[0].behavior = Behavior::Spin;
    scene.objects[1].parent = Some(scene.objects[0].id);
    assert!(scene.migrate(1).is_err());
    assert_eq!(scene.version, 2);
    for _ in 0..100 {
        let mut r = Runtime::new(&scene);
        for _ in 0..60 {
            r.step(
                &Input {
                    throttle: 0.,
                    steering: 0.,
                },
                0.,
            );
        }
        assert_eq!(r.scene.objects[1].rotation, 90.);
        assert!((r.scene.objects[1].position[0] + 4.).abs() < 1e-8);
        assert_eq!(r.graph.entities.len(), 3);
    }
}
