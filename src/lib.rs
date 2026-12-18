//! OpenWorld Engine. Scenes, static meshes, textures, runtime and software
//! rendering are reusable without an editor, window or display server.
//!
//! ```
//! use openworld_engine::{Scene, Input, runtime::Runtime, render::Frame, assets::Library};
//! let scene=Scene::default();
//! let mut world=Runtime::new(&scene);
//! world.step(&Input{throttle:1.,steering:0.},0.);
//! let mut frame=Frame::editor();
//! frame.scene((320,180),world.scene(),&Library::default(),
//!              ([0.,3.,-14.],0.5,6.),None,world.car.as_ref());
//! assert_eq!(frame.rgb.len(),320*180);
//! ```
pub mod assets;
pub mod bay;
mod collision;
pub mod courier;
pub mod film;
mod glb;
pub mod globe;
pub mod graph;
mod hierarchy;
mod jpeg;
pub mod lighting;
pub mod racing;
pub mod render;
pub mod runtime;
pub mod starter;
mod support;
use runtime::{Behavior, Game};
fn default_rate() -> f64 {
    90.
}

use serde::{Deserialize, Serialize};
use std::io;

pub const TILE: f64 = 64.0;
pub const STEP: f64 = 1.0 / 60.0;
pub const EARTH_TEST_OFFSET: f64 = 6_378_137.0;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Surface {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "zero_byte")]
    pub rebound: u8,
    #[serde(default, skip_serializing_if = "zero_byte")]
    pub collision_group: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub collection: String,
    #[serde(default, skip_serializing_if = "zero_byte")]
    pub layer: u8,
    #[serde(default, skip_serializing_if = "zero_byte")]
    pub groups: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<graph::Graph>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pbr: Option<lighting::Finish>,
    pub tint: Option<u32>,
    pub uv: [f32; 2],
    pub collision: bool,
}
fn zero_byte(v: &u8) -> bool {
    *v == 0
}
impl Default for Surface {
    fn default() -> Self {
        Self {
            pivot: None,
            rebound: 0,
            collision_group: 0,
            collection: String::new(),
            layer: 0,
            groups: 0,
            normal: None,
            locked: false,
            hidden: false,
            graph: None,
            pbr: None,
            tint: None,
            uv: [1.; 2],
            collision: true,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Object {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    #[serde(default)]
    pub behavior: Behavior,
    #[serde(default = "default_rate")]
    pub rate: f64,
    #[serde(default)]
    pub surface: Surface,
    pub id: u32,
    pub name: String,
    pub position: [f64; 3],
    pub rotation: f64,
    #[serde(default)]
    pub tilt: [f64; 2],
    pub scale: [f64; 3],
    pub asset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irradiance: Option<render::gi::Volume>,
    #[serde(default)]
    pub game: Game,
    #[serde(default)]
    pub road: bool,
    pub version: u32,
    pub objects: Vec<Object>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            irradiance: None,
            version: 1,
            game: Default::default(),
            road: false,
            objects: [
                ("Werkstatt", [-9., 2., -10.], [8., 4., 7.]),
                ("Depot", [10., 3., -15.], [10., 6., 9.]),
                ("Turm", [-12., 6., -35.], [6., 12., 6.]),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (name, position, scale))| Object {
                parent: None,
                id: i as u32 + 1,
                name: name.into(),
                position,
                rotation: 0.,
                tilt: [0.; 2],
                scale,
                asset: None,
                surface: Surface::default(),
                behavior: Default::default(),
                rate: 90.,
                texture: None,
            })
            .collect(),
        }
    }
}

impl Object {
    /// Conservative local bounds for X/Z tilt, followed by exact yaw in the footprint test.
    pub fn axes(&self) -> [[f64; 3]; 3] {
        support::Bounds::new(self).axes
    }
    pub fn pivot_world(&self) -> [f64; 3] {
        let Some(p) = self.surface.pivot else {
            return self.position;
        };
        let axes = self.axes();
        std::array::from_fn(|i| {
            self.position[i]
                + (0..3)
                    .map(|k| axes[k][i] * p[k] * self.scale[k])
                    .sum::<f64>()
        })
    }
    pub fn collision_size(&self) -> [f64; 3] {
        if self.tilt == [0.; 2] {
            return self.scale;
        }
        let [w, h, d] = self.scale;
        let (a, b) = self.tilt[0].to_radians().sin_cos();
        let (c, e) = self.tilt[1].to_radians().sin_cos();
        let vertical = b.abs() * h + a.abs() * d;
        [
            e.abs() * w + c.abs() * vertical,
            c.abs() * w + e.abs() * vertical,
            a.abs() * h + b.abs() * d,
        ]
    }
}
impl Scene {
    pub fn migrate(&mut self, version: u32) -> io::Result<()> {
        self.validate()?;
        let old = self.version;
        self.version = version;
        if let Err(e) = self.validate() {
            self.version = old;
            return Err(e);
        }
        Ok(())
    }
    pub fn validate(&self) -> io::Result<()> {
        let mut ids = std::collections::HashSet::new();
        if let Some(camera) = self.game.film
            && (self.version < 3 || !camera.valid())
        {
            return Err(io::Error::other("Film settings require schema 3 and valid camera parameters"));
        }
        if self.game.lens.is_some_and(|[p, d]| {
            self.version < 3 || !(-1.54..=1.54).contains(&p) || !(0.1..=10000.).contains(&d)
        }) || self.game.hour.is_some_and(|h| h >= 24)
            || self.irradiance.as_ref().is_some_and(|v| !v.valid())
            || (self.game.live_gi && self.irradiance.is_some())
            || (self.version < 3
                && (self.irradiance.is_some() || self.game.live_gi || self.game.hour.is_some()))
        {
            return Err(io::Error::other("Invalid scene lighting or schema"));
        }
        let mut graphs = std::collections::HashSet::new();
        for graph in self.objects.iter().filter_map(|o| o.surface.graph.as_ref()) {
            if self.version < 3 || (graphs.insert(graph) && graphs.len() > 128) {
                return Err(io::Error::other(
                    "Graph requires schema 3 and at most 128 variants",
                ));
            }
            graph.validate().map_err(io::Error::other)?;
        }
        if !(-8.0..=8.0).contains(&self.game.exposure)
            || (self.version == 1
                && (self.game.exposure != 0.
                    || self.objects.iter().any(|o| o.surface.pbr.is_some())))
            || self
                .objects
                .iter()
                .filter(|o| {
                    o.surface
                        .pbr
                        .is_some_and(|p| p.light != lighting::Kind::Off)
                })
                .count()
                > 16
        {
            return Err(io::Error::other(
                "Invalid exposure, schema or more than 16 lights",
            ));
        }
        if self.objects.iter().any(|o| o.parent.is_some()) {
            if self.version < 2 {
                return Err(io::Error::other("Parent links require schema 2"));
            }
            if self.objects.iter().any(|p| {
                p.behavior == Behavior::Pickup
                    && self.objects.iter().any(|o| o.parent == Some(p.id))
            }) {
                return Err(io::Error::other("Pickup cannot parent children"));
            }
            ridgeline_kernel::Hierarchy::build(self.objects.iter().map(|o| (o.id, o.parent)))
                .map_err(io::Error::other)?;
        }
        if self
            .game
            .spawn
            .iter()
            .any(|a| !a.is_finite() || a.abs() > 1e9)
            || !(1..=3).contains(&self.version)
            || (self.game.courier && (!self.game.bay || self.game.free_camera))
            || (self.game.bay && self.version != 3)
            || self.objects.len() > 2_000
            || self.objects.iter().any(|o| {
                o.surface
                    .pivot
                    .is_some_and(|p| p.iter().any(|v| !v.is_finite() || v.abs() > 100.))
                    || o.surface.collection.len() > 96
                    || o.surface.collection.chars().any(char::is_control)
                    || o.surface.rebound > 100
                    || o.surface.collision_group > 7
                    || o.surface.layer > 7
                    || o.id == 0
                    || !ids.insert(o.id)
                    || o.name.len() > 200
                    || !o.rate.is_finite()
                    || o.rate.abs() > 3600.
                    || o.surface.pbr.is_some_and(|p| !p.valid())
                    || o.surface.tint.is_some_and(|c| c > 0xffffff)
                    || o.surface.uv.iter().any(|u| !(0.01..=256.).contains(u))
                    || !o.rotation.is_finite()
                    || o.tilt.iter().any(|a| !a.is_finite())
                    || o.position.iter().any(|v| !v.is_finite() || v.abs() > 1e9)
                    || o.scale.iter().any(|v| !(0.001..=10_000.).contains(v))
                    || o.surface.normal.as_ref().is_some_and(|id| !valid_asset(id))
                    || o.texture.as_ref().is_some_and(|id| !valid_asset(id))
                    || o.asset.as_ref().is_some_and(|id| !valid_asset(id))
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Ungültige Szene",
            ));
        }
        Ok(())
    }
}

pub fn valid_asset(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Default, Deserialize)]
pub struct Input {
    pub throttle: f64,
    pub steering: f64,
}

#[derive(Serialize)]
pub struct WorldTile {
    pub cell: [i64; 2],
    pub road: Option<[f64; 2]>,
    pub buildings: Vec<Building>,
}

#[derive(Serialize)]
pub struct Building {
    pub position: [f64; 3],
    pub size: [f64; 3],
}

impl WorldTile {
    fn generate(cell: [i64; 2], road_x: f64) -> Self {
        let x = cell[0] as f64 * TILE;
        let z = cell[1] as f64 * TILE;
        let road_min = (road_x - 4.).max(x);
        let road_max = (road_x + 4.).min(x + TILE);
        let road = (road_min < road_max).then_some([road_min, road_max]);

        let mut buildings = Vec::new();
        // Keep the first block clear for objects placed in the editor.
        if !(cell[1] == -1 && road.is_some()) {
            for (slot, (dx, dz)) in [(16., 18.), (48., 44.)].into_iter().enumerate() {
                let center = x + dx;
                if (center - road_x).abs() >= 14. {
                    let seed =
                        (cell[0] - crate::cell(road_x)) * 31 + cell[1] * 19 + slot as i64 * 7;
                    let height = 5. + seed.rem_euclid(17) as f64;
                    buildings.push(Building {
                        position: [center, height * 0.5, z + dz],
                        size: [12., height, 14.],
                    });
                }
            }
        }
        Self {
            cell,
            road,
            buildings,
        }
    }
}

#[derive(Serialize)]
pub struct Drive {
    #[serde(skip)]
    pub rider: Option<courier::Rider>,
    pub run: Option<bay::Run>,
    pub position: [f64; 3],
    pub yaw: f64,
    pub speed: f64,
    pub velocity: [f64; 2],
    pub steering: f64,
    pub origin: [f64; 3],
    pub tiles: Vec<WorldTile>,
    pub transitions: usize,
    pub road_x: f64,
}

impl Drive {
    pub fn new(offset: f64) -> Self {
        let mut drive = Self {
            rider: None,
            run: None,
            position: [offset, 0.55, 0.],
            yaw: 0.,
            speed: 0.,
            velocity: [0.; 2],
            steering: 0.,
            origin: [0.; 3],
            tiles: Vec::new(),
            transitions: 0,
            road_x: offset,
        };
        drive.update_tiles();
        drive
    }

    pub fn step(&mut self, input: &Input, scene: &Scene) {
        self.step_indexed(input, scene, None)
    }
    fn step_indexed(&mut self, input: &Input, scene: &Scene, index: Option<&collision::Index>) {
        let paved = if self.run.is_some() {
            bay::asphalt(self.position[0], self.position[2])
        } else {
            (self.position[0] - self.road_x).abs() <= 4.
        };
        let grip: f64 = if paved { 1. } else { 0.48 };
        let (sin, cos) = self.yaw.sin_cos();
        let forward = self.velocity[0] * sin - self.velocity[1] * cos;
        let target_steering = input.steering.clamp(-1., 1.);
        self.steering += (target_steering - self.steering) * (1. - (-11. * STEP).exp());
        let steer_angle = self.steering * 0.53 / (1. + forward.abs() * 0.026);
        let turn_rate = forward * steer_angle.tan() / 2.65;
        let slide = self.run.as_ref().is_some_and(|r| r.slide);
        let max_turn_rate = if self.run.is_some() {
            if slide { 2.6 } else { 1.75 }
        } else {
            9.81 * grip / forward.abs().max(2.)
        };
        let turn_rate = if slide { turn_rate * 1.6 } else { turn_rate };
        self.yaw = (self.yaw + turn_rate.clamp(-max_turn_rate, max_turn_rate) * STEP)
            .rem_euclid(std::f64::consts::TAU);

        let (sin, cos) = self.yaw.sin_cos();
        let forward = self.velocity[0] * sin - self.velocity[1] * cos;
        let side = self.velocity[0] * cos + self.velocity[1] * sin;
        let throttle = input.throttle.clamp(-1., 1.);
        let braking = throttle < 0. && forward > 0.4;
        let acceleration = if braking {
            22.
        } else if throttle < 0. {
            6.
        } else {
            14.
        };
        let drag = if grip == 1. { 0.21 } else { 0.92 };
        let mut turbo = false;
        if let Some(run) = &mut self.run {
            turbo = run.thrust && run.boost > 0. && throttle > 0. && paved;
            run.boost = (run.boost
                + if turbo {
                    -STEP * 0.32
                } else if !run.thrust {
                    STEP * 0.055
                } else {
                    0.
                })
            .clamp(0., 1.);
            run.lean += (self.steering * (forward / 25.).clamp(-1., 1.) * 6. - run.lean) * 0.12;
            run.squat += ((if braking { -4. } else { throttle * 1.7 }) - run.squat) * 0.1;
        }
        let driven =
            forward + (throttle * acceleration * grip + if turbo { 17. } else { 0. }) * STEP;
        let forward = if braking { driven.max(0.) } else { driven };
        self.speed = (forward * (-drag * STEP).exp()).clamp(
            -8.,
            if turbo {
                54.
            } else if grip == 1. {
                39.
            } else {
                18.
            },
        );
        let side = side * (if slide { -2.5 } else { -7. } * grip * STEP).exp();
        if slide {
            self.speed *= 0.995;
        }
        self.velocity = [
            self.speed * sin + side * cos,
            -self.speed * cos + side * sin,
        ];

        let mut next = self.position;
        next[0] += self.velocity[0] * STEP;
        next[2] += self.velocity[1] * STEP;

        let car = collision::Car {
            pos: next,
            sin,
            cos,
        };
        let blocked = if let Some(index) = index {
            index.blocked(scene, &car)
        } else {
            scene.objects.iter().any(|o| car.hits(o))
        };
        let blocked_by_tile = self
            .tiles
            .iter()
            .flat_map(|t| &t.buildings)
            .any(|b| car.overlaps(b.position, b.size, 0.));
        if blocked || blocked_by_tile {
            self.velocity = [0.; 2];
            self.speed = 0.;
        } else {
            self.position = next;
        }
        if let Some(run) = &mut self.run {
            run.update(self.position, self.speed);
        }
        self.update_tiles();
    }

    fn update_tiles(&mut self) {
        let x = cell(self.position[0]);
        let z = cell(self.position[2]);
        let origin = [x as f64 * TILE, 0., z as f64 * TILE];
        if origin == self.origin && !self.tiles.is_empty() {
            return;
        }
        if !self.tiles.is_empty() {
            self.transitions += 1;
        }
        self.origin = origin;
        let mut previous: std::collections::BTreeMap<_, _> = std::mem::take(&mut self.tiles)
            .into_iter()
            .map(|tile| (tile.cell, tile))
            .collect();
        for row in z - 2..=z + 2 {
            for col in x - 2..=x + 2 {
                let cell = [col, row];
                let tile = previous
                    .remove(&cell)
                    .unwrap_or_else(|| WorldTile::generate(cell, self.road_x));
                self.tiles.push(tile);
            }
        }
    }
}

pub fn cell(value: f64) -> i64 {
    (value / TILE).floor() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_crossings_keep_ground_contact_at_earth_scale() {
        let input = Input {
            throttle: 1.,
            steering: 0.,
        };
        let scene = Scene::default();
        let mut local = Drive::new(0.);
        let mut distant = Drive::new(EARTH_TEST_OFFSET);
        for _ in 0..600 {
            local.step(&input, &scene);
            distant.step(&input, &scene);
            assert_eq!(local.position[2], distant.position[2]);
            assert_eq!(distant.position[1], 0.55);
            assert_eq!(local.speed, distant.speed);
            assert_eq!(distant.tiles.len(), 25);
        }
        assert!(distant.transitions >= 3);
    }

    #[test]
    fn collision_works_at_both_distances() {
        for offset in [0., EARTH_TEST_OFFSET] {
            let mut scene = Scene::default();
            scene.objects[0].position = [offset, 1., -8.];
            let mut car = Drive::new(offset);
            for _ in 0..180 {
                car.step(
                    &Input {
                        throttle: 1.,
                        steering: 0.,
                    },
                    &scene,
                );
            }
            assert!(car.position[2] > -4.);
            assert_eq!(car.speed, 0.);
        }
    }

    #[test]
    fn streamed_buildings_block_vehicle_and_regenerate_when_revisited() {
        let mut car = Drive::new(0.);
        let building = car
            .tiles
            .iter()
            .find(|tile| tile.cell == [0, 0])
            .unwrap()
            .buildings[0]
            .position;
        car.position = [building[0], 0.55, building[2] + 10.];
        for _ in 0..180 {
            car.step(
                &Input {
                    throttle: 1.,
                    steering: 0.,
                },
                &Scene::default(),
            );
        }
        assert_eq!(car.speed, 0.);
        assert!(car.position[2] >= building[2] + 7.8);

        car.position[2] += TILE * 5.;
        car.update_tiles();
        assert!(!car.tiles.iter().any(|tile| tile.cell == [0, 0]));
        car.position[2] = 0.;
        car.update_tiles();
        let tile = car.tiles.iter().find(|tile| tile.cell == [0, 0]).unwrap();
        assert_eq!(tile.buildings[0].position, building);
    }

    #[test]
    fn braking_and_low_grip_change_vehicle_speed() {
        let scene = Scene {
            irradiance: None,
            version: 1,
            game: Default::default(),
            road: false,
            objects: Vec::new(),
        };
        let mut road = Drive::new(0.);
        let mut shoulder = Drive::new(0.);
        shoulder.position[0] = 4.5;
        let gas = Input {
            throttle: 1.,
            steering: 0.,
        };
        for _ in 0..60 {
            road.step(&gas, &scene);
            shoulder.step(&gas, &scene);
        }
        let speed = road.speed;
        assert!(speed > 2. * shoulder.speed);
        let brake = Input {
            throttle: -1.,
            steering: 0.,
        };
        for _ in 0..15 {
            road.step(&brake, &scene);
        }
        assert!(road.speed > 0. && road.speed < speed);
    }

    #[test]
    fn scene_round_trip_preserves_ids_and_transforms() {
        let scene = Scene::default();
        let decoded: Scene = serde_json::from_slice(&serde_json::to_vec(&scene).unwrap()).unwrap();
        decoded.validate().unwrap();
        assert_eq!(scene, decoded);
    }
}
