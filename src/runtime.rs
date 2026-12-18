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
    Drop,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize, Serialize)]
pub struct Game {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub courier: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sun_shadows: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hour: Option<u8>,
    #[serde(default)]
    pub live_gi: bool,
    /// Optional free-camera pitch in radians and distance to the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<[f64; 2]>,
    #[serde(default)]
    pub bay: bool,
    #[serde(default)]
    pub exposure: f32,
    /// None preserves the original per-material display transform.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub film: Option<crate::film::Settings>,
    #[serde(default)]
    pub free_camera: bool,
    #[serde(default)]
    pub spawn: [f64; 3], // x, z, yaw in degrees
}
use ridgeline_kernel::{Hierarchy, Phase, Plugin, Schedule};
fn animate(scene: &mut Scene, time: f64) {
    for o in &mut scene.objects {
        match o.behavior {
            Behavior::Static | Behavior::Drop => (),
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
    falling: std::collections::BTreeMap<u32, f64>,
    systems: Schedule<Scene>,
    graph: Hierarchy,
    local: Option<Scene>,
    bind: Vec<crate::hierarchy::Pose>,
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
            if source.game.bay {
                d.run = Some(Default::default());
            }
            d.position = [x, 0.55, z];
            d.yaw = yaw;
            d.update_tiles();
            if source.game.courier {
                d.rider = Some(crate::courier::Rider::new(&d));
            }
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
            bind: if graph.order.is_empty() {
                Vec::new()
            } else {
                scene
                    .objects
                    .iter()
                    .map(crate::hierarchy::Pose::from)
                    .collect()
            },
            falling: scene
                .objects
                .iter()
                .filter(|o| o.parent.is_none() && o.behavior == Behavior::Drop)
                .map(|o| (o.id, 0.))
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
    /// Set a pose in the authored coordinate frame before inherited motion.
    /// The next fixed tick resolves descendants. No editor data is modified.
    pub fn set_pose(
        &mut self,
        id: u32,
        position: [f64; 3],
        rotation: f64,
        tilt: [f64; 2],
        scale: [f64; 3],
    ) -> Result<(), String> {
        if position.iter().any(|v| !v.is_finite() || v.abs() > 1e9)
            || !rotation.is_finite()
            || tilt.iter().any(|v| !v.is_finite())
            || scale.iter().any(|v| !(0.001..=10000.).contains(v))
        {
            return Err("Invalid pose".into());
        }
        let scene = self.local.as_mut().unwrap_or(&mut self.scene);
        let o = scene
            .objects
            .iter_mut()
            .find(|o| o.id == id)
            .ok_or("Unknown object")?;
        o.position = position;
        o.rotation = rotation;
        o.tilt = tilt;
        o.scale = scale;
        if self.local.is_none() {
            self.index = super::collision::Index::new(&self.scene)
        }
        Ok(())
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
        if !self.falling.is_empty() {
            drop_boxes(local, &mut self.falling);
        }
        self.systems.run(Phase::Fixed, local, time);
        if let Some(local) = &self.local {
            for (dst, src) in self.scene.objects.iter_mut().zip(&local.objects) {
                dst.position = src.position;
                dst.rotation = src.rotation;
                dst.scale = src.scale;
                dst.tilt = src.tilt;
            }
            for &(child, parent) in &self.graph.order {
                let (p, c) = if parent < child {
                    let (a, b) = self.scene.objects.split_at_mut(child);
                    (&a[parent], &mut b[0])
                } else {
                    let (a, b) = self.scene.objects.split_at_mut(parent);
                    (&b[0], &mut a[child])
                };
                self.bind[parent].inherit(p, c);
            }
            self.index = super::collision::Index::new(&self.scene);
        }
        let pos = if let Some(car) = &mut self.car {
            if let Some(mut rider) = car.rider.take() {
                if rider.driving {
                    car.step_indexed(controls, &self.scene, Some(&self.index));
                }
                rider.tick(car, &self.scene, controls, orbit);
                car.rider = Some(rider);
            } else {
                car.step_indexed(controls, &self.scene, Some(&self.index));
            }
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
    pub fn interact(&mut self) {
        if !self.paused
            && let Some(car) = &mut self.car
        {
            car.interact(&self.scene);
        }
    }
    pub fn recover(&mut self) {
        if let Some(d) = &mut self.car {
            if let Some(r) = &mut d.rider {
                r.yaw = if r.driving { d.yaw } else { r.facing };
                r.pitch = 0.18;
                r.zoom = 1.;
                return;
            }
            d.recover_bay();
            self.previous = None;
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

// Fixed vertical motion for root boxes. Process lower supports first.
fn drop_boxes(scene: &mut Scene, speeds: &mut std::collections::BTreeMap<u32, f64>) {
    let mut order: Vec<_> = scene
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| o.behavior == Behavior::Drop && o.parent.is_none())
        .map(|(i, _)| i)
        .collect();
    order.sort_by(|&a, &b| scene.objects[a].position[1].total_cmp(&scene.objects[b].position[1]));
    use crate::support::Bounds;
    let mut bounds: Vec<_> = scene.objects.iter().map(Bounds::new).collect();
    for i in order {
        let o = &scene.objects[i];
        let speed = speeds.entry(o.id).or_default();
        *speed -= 9.81 * STEP;
        let next = o.position[1] + *speed * STEP;
        let mut floor = bounds[i].floor();
        if o.surface.collision {
            for (j, p) in scene.objects.iter().enumerate() {
                if i == j
                    || p.parent.is_some()
                    || !p.surface.collision
                    || p.surface.collision_group != o.surface.collision_group
                    || !matches!(p.behavior, Behavior::Static | Behavior::Drop)
                {
                    continue;
                }
                if let Some(y) = bounds[i].support(&bounds[j])
                    && y <= o.position[1] + 1e-7
                {
                    floor = floor.max(y);
                }
            }
        }
        if next <= floor {
            *speed = if *speed < -0.5 {
                -*speed * f64::from(o.surface.rebound) / 100.
            } else {
                0.
            };
        }
        scene.objects[i].position[1] = next.max(floor);
        bounds[i] = Bounds::new(&scene.objects[i]);
    }
}
pub fn playground() -> Scene {
    let mut s = Scene {
        version: 3,
        ..Default::default()
    };
    for (i, o) in s.objects.iter_mut().enumerate() {
        o.position = [0., [0.25, 4., 9.][i], -9.];
        o.scale = if i == 0 {
            [6., 0.5, 6.]
        } else {
            o.behavior = Behavior::Drop;
            [2.; 3]
        };
        o.name = format!("Stack {i}");
        o.surface.tint = Some([0x467796, 0xff9638, 0x42d7bb][i]);
    }
    s
}
#[test]
fn stack_and_fast_drop() {
    let s = playground();
    for fps in [30, 60, 144] {
        let mut rt = Runtime::new(&s);
        for frame in 0..fps * 4 {
            for _ in frame * 60 / fps..(frame + 1) * 60 / fps {
                rt.step(&Input::default(), 0.);
            }
        }
        assert_eq!(rt.scene.objects[1].position[1], 1.5);
        assert_eq!(rt.scene.objects[2].position[1], 3.5);
    }
    let mut rt = Runtime::new(&s);
    rt.falling.insert(s.objects[1].id, -1000.);
    rt.step(&Input::default(), 0.);
    assert_eq!(rt.scene.objects[1].position[1], 1.5);
    assert_eq!(s.objects[1].position[1], 4.);
}

#[test]
fn slope_tunnel_and_rebound_replay() {
    let mut reference = None;
    for fps in [30, 60, 144] {
        let mut s = playground();
        s.objects.truncate(2);
        s.objects[0].position[1] = 2.;
        s.objects[0].tilt[1] = 30.;
        s.objects[1].position[1] = 12.;
        let mut r = Runtime::new(&s);
        r.falling.insert(s.objects[1].id, -1500.);
        let mut bounce = Runtime::new(&s);
        bounce.scene.objects[1].surface.rebound = 75;
        let mut group = Runtime::new(&s);
        group.scene.objects[1].surface.collision_group = 1;
        let mut peak = 0f64;
        for frame in 0..fps * 4 {
            for _ in frame * 60 / fps..(frame + 1) * 60 / fps {
                for sim in [&mut r, &mut bounce, &mut group] {
                    sim.step(&Input::default(), 0.);
                }
                peak = peak.max(bounce.falling[&s.objects[1].id]);
            }
        }
        let top = 3. + 0.25 / 30f64.to_radians().cos() + 30f64.to_radians().tan();
        let result = [
            r.scene.objects[1].position[1],
            bounce.scene.objects[1].position[1],
            peak,
            group.scene.objects[1].position[1],
        ];
        assert!((result[0] - top).abs() < 1e-8);
        assert!(peak > 5.);
        assert_eq!(result[3], 1.);
        if let Some(previous) = reference {
            assert_eq!(result, previous);
        }
        reference = Some(result);
    }
}

#[test]
fn nested_full_pose_in_play() {
    let mut s = Scene {
        version: 3,
        ..Default::default()
    };
    for (i, o) in s.objects.iter_mut().enumerate() {
        o.position = [0., i as f64, 0.];
        o.scale = [1.; 3];
    }
    s.objects[1].parent = Some(s.objects[0].id);
    s.objects[2].parent = Some(s.objects[1].id);
    s.objects.reverse();
    let mut rt = Runtime::new(&s);
    let id = s.objects[2].id;
    rt.set_pose(id, [0.; 3], 0., [90., 0.], [2.; 3]).unwrap();
    assert!(rt.set_pose(id, [0.; 3], 0., [0.; 2], [0.; 3]).is_err());
    for _ in 0..10 {
        rt.step(
            &Input {
                throttle: 0.,
                steering: 0.,
            },
            0.,
        );
        let child = &rt.scene.objects[0];
        assert!((child.position[2] - 4.).abs() < 1e-8);
        assert!(child.position[1].abs() < 1e-8);
        assert_eq!(child.scale, [2.; 3]);
        assert!((child.tilt[0] - 90.).abs() < 1e-8);
    }
}
