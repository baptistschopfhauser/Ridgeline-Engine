use super::*;
const LEVELS: &str = "project-data/levels";
const RECOVERY: &str = "project-data/autosave";
#[derive(Default)]
pub struct Levels {
    pub show: bool,
    pub paths: Vec<std::path::PathBuf>,
    pub page: usize,
    pub last: Option<Instant>,
    pub pending: bool,
}
impl Levels {
    pub fn refresh(&mut self) {
        self.paths.clear();
        for dir in [RECOVERY, LEVELS] {
            let Ok(files) = fs::read_dir(dir) else {
                continue;
            };
            for file in files.flatten() {
                if file.file_type().is_ok_and(|t| t.is_file())
                    && assets::ext(&file.path()) == "json"
                {
                    self.paths.push(file.path())
                }
            }
        }
        self.paths.sort_by_cached_key(|p| {
            std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok())
        });
        self.page = 0;
    }
    pub fn snapshot(&mut self, s: &Scene, label: &str) -> io::Result<()> {
        if label.is_empty()
            || label.len() > 48
            || !label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' '))
        {
            return Err(io::Error::other("Use 1-48 letters, digits, spaces, - or _"));
        }
        let name = format!("{LEVELS}/level_{}.json", label.replace(' ', "_"));
        s.validate()?;
        fs::create_dir_all(LEVELS)?;
        use std::io::Write;
        let mut file = fs::File::create_new(name)?;
        file.write_all(&serde_json::to_vec_pretty(s)?)?;
        file.sync_all()?;
        self.refresh();
        Ok(())
    }
    pub fn autosave(&mut self, s: &Scene) -> io::Result<()> {
        let slot = (0..3)
            .map(|i| format!("{RECOVERY}/Auto_{}.json", i + 1))
            .min_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
            .unwrap();
        save(s, &slot)?;
        self.pending = false;
        if self.show {
            self.refresh()
        }
        Ok(())
    }
}
impl Studio {
    pub fn replace_scene(&mut self, s: Scene, label: String) {
        if self.history.len() == 64 {
            self.history.remove(0);
        }
        self.history.push(std::mem::replace(&mut self.scene, s));
        self.redo.clear();
        self.marked.clear();
        self.sel = 0;
        self.scroll = 0;
        self.repaint = true;
        self.dirty = true;
        self.levels.pending = true;
        self.status = label;
        self.levels.show = false;
        self.center = [0., 4., -16.];
        self.zoom = 13.;
        self.angle = 0.55;
        self.fly.pitch = 0.6_f64.asin();
    }
    pub fn load_level(&mut self, i: usize) {
        let Some(p) = self.levels.paths.get(i) else {
            return;
        };
        match load(p.to_str().unwrap_or_default()) {
            Ok(s) => self.replace_scene(
                s,
                format!(
                    "Loaded {}  /  Undo to return",
                    p.file_stem().unwrap_or_default().to_string_lossy()
                ),
            ),
            Err(e) => self.status = format!("Cannot open level: {e}"),
        }
    }
}
pub fn demo(lib: &Library) -> Scene {
    let id = |name: &str| {
        lib.items
            .iter()
            .find(|it| {
                it.path.file_name().is_some_and(|s| s == name)
                    && it.path.parent().is_some_and(|p| p.ends_with("Starter"))
            })
            .map(|it| it.id.clone())
    };
    let mut objects = vec![];
    let mut place =
        |name: &str, x: f64, z: f64, scale: [f64; 3], yaw: f64, mesh: &str, texture: &str| {
            objects.push(Object {
                parent: None,
                id: objects.len() as u32 + 1,
                name: name.into(),
                position: [x, scale[1] / 2., z],
                rotation: yaw,
                tilt: [0.; 2],
                scale,
                asset: id(mesh),
                texture: id(texture),
                behavior: Default::default(),
                rate: 90.,
                surface: openworld_engine::Surface {
                    tint: if name == "Pine" {
                        Some([0x4ab18d, 0x68bb94, 0x318e78][(x.abs() as usize) % 3])
                    } else {
                        None
                    },
                    ..Default::default()
                },
            });
        };
    place(
        "Service garage",
        -10.,
        -13.,
        [7., 5.2, 6.],
        15.,
        "Cabin.obj",
        "Brick.png",
    );
    place(
        "Control tower",
        11.,
        -22.,
        [6., 11., 6.],
        0.,
        "",
        "Facade.png",
    );
    place("Grandstand", 11., -10., [7., 4., 11.], 0., "", "Facade.png");
    place(
        "Workshop",
        -12.,
        -27.,
        [9., 6.5, 8.],
        -10.,
        "Cabin.obj",
        "Checker.png",
    );
    for side in [-1., 1.] {
        for j in 0..4 {
            place(
                "Safety rail",
                side * 5.6,
                -7. - j as f64 * 6.,
                [0.35, 0.85, 4.8],
                0.,
                "",
                "Stripes.png",
            );
        }
        for (j, (x, z)) in [(8., -2.), (13., -2.), (9., -34.), (14., -36.), (17., -17.)]
            .into_iter()
            .enumerate()
        {
            place(
                "Pine",
                side * x,
                z,
                [3., 5. + (j % 3) as f64, 3.],
                j as f64 * 14.,
                "Pine.obj",
                "",
            );
        }
    }
    for z in [-6., -15., -24., -33.] {
        place("Pickup", 0., z, [0.95, 0.95, 0.95], 45., "", "");
    }
    for o in &mut objects {
        if o.name == "Pickup" {
            o.position[1] = 1.;
            o.behavior = Behavior::Pickup;
            o.surface.tint = Some(0xffcd39);
            o.rate = 120.;
        }
    }
    Scene {
        irradiance: None,
        version: 1,
        game: Default::default(),
        road: true,
        objects,
    }
}

pub fn district(lib: &Library) -> Scene {
    let mut scene = demo(lib);
    let block = scene.objects.clone();
    for i in 1..10 {
        for src in &block {
            let mut o = src.clone();
            o.id = scene.objects.len() as u32 + 1;
            o.position[2] -= 40. * i as f64;
            if o.behavior == Behavior::Pickup {
                o.position[0] = 2.2 * (o.position[2] * 0.07).sin();
            } else if o.name == "Control tower" || o.name == "Grandstand" {
                o.scale[1] += ((i * 7 + o.id as usize) % 13) as f64;
                o.position[1] = o.scale[1] * 0.5;
                o.surface.tint = Some([0xa3dafa, 0xffcb98, 0xb7ffe1][i % 3]);
            }
            scene.objects.push(o);
        }
    }
    scene
}

pub fn lab() -> Scene {
    use openworld_engine::lighting::{Finish, Kind};
    let mut s = Scene::default();
    let template = s.objects.remove(0);
    s.objects.clear();
    s.version = 2;
    s.game.free_camera = true;
    s.game.spawn = [0., -4., 0.];
    let mut add = |name: String, pos, scale, color, m| {
        let mut o = template.clone();
        o.id = s.objects.len() as u32 + 1;
        o.name = name;
        o.position = pos;
        o.scale = scale;
        o.surface.tint = Some(color);
        o.surface.pbr = Some(m);
        s.objects.push(o);
    };
    for row in 0..4 {
        for col in 0..7 {
            let t = col as f32 / 6.;
            let metallic = row as f32 / 3.;
            add(
                format!("Sample {} / {}", row + 1, col + 1),
                [(col as f64 - 3.) * 2.35, 1., -20.5 + row as f64 * 3.],
                [2.; 3],
                0xe39645,
                Finish {
                    sphere: true,
                    roughness: 0.08 + 0.9 * t,
                    metallic,
                    ..Default::default()
                },
            );
        }
    }
    for (x, color, name) in [(-7., 0xffb373, "Warm key"), (7., 0x80ccff, "Cool rim")] {
        add(
            name.into(),
            [x, 4., -16.],
            [0.44; 3],
            color,
            Finish {
                light: Kind::Point,
                power: 130.,
                emission: 5.,
                sphere: true,
                ..Default::default()
            },
        );
    }
    s
}

/// Three materials under a louvered skylight. Scale is in metres.
pub fn gallery() -> Scene {
    use openworld_engine::lighting::{Finish, Kind};
    let mut scene = Scene {
        version: 3,
        ..Default::default()
    };
    scene.game.free_camera = true;
    scene.game.spawn = [0., -10., 0.];
    scene.game.lens = Some([0.19, 13.6]);
    scene.game.hour = Some(10);
    scene.game.live_gi = true;
    scene.game.sun_shadows = true;
    let template = scene.objects.remove(0);
    scene.objects.clear();
    let mut add = |name: &str, pos, scale, c, finish: Finish| {
        let mut o = template.clone();
        o.id = scene.objects.len() as u32 + 1;
        o.name = name.into();
        o.position = pos;
        o.scale = scale;
        o.surface.pbr = Some(finish);
        o.surface.tint = Some(c);
        scene.objects.push(o);
    };
    let stone = Finish {
        roughness: 0.86,
        ..Default::default()
    };
    let black = 0x202635;
    let brass = Finish {
        roughness: 0.28,
        metallic: 0.82,
        ..Default::default()
    };
    add(
        "Porcelain",
        [-3.1, 1.66, -9.6],
        [2.12; 3],
        0xfaf2db,
        Finish {
            sphere: true,
            ..stone
        },
    );
    add(
        "Burnished copper",
        [0., 2.23, -10.7],
        [2.7; 3],
        0xffae6c,
        Finish {
            sphere: true,
            roughness: 0.22,
            metallic: 0.9,
            ..stone
        },
    );
    add(
        "Cobalt enamel",
        [3.05, 1.45, -8.8],
        [1.9; 3],
        0x277496,
        Finish {
            sphere: true,
            coat: true,
            roughness: 0.18,
            metallic: 0.4,
            ..stone
        },
    );
    for (x, z, h, w) in [
        (-3.1, -9.6, 0.6, 2.4),
        (0., -10.7, 0.88, 3.05),
        (3.05, -8.8, 0.5, 2.25),
    ] {
        add("Basalt plinth", [x, h * 0.5, z], [w, h, w], black, stone);
        add(
            "Brass inlay",
            [x, h - 0.085, z],
            [w + 0.012, 0.035, w + 0.012],
            0xefad62,
            brass,
        );
    }
    add(
        "Pale limestone",
        [0., -0.12, -9.],
        [14., 0.24, 14.],
        0xd4cab8,
        stone,
    );
    add(
        "Ochre wall",
        [-6.2, 3.5, -9.],
        [0.2, 7., 12.],
        0xca4a28,
        stone,
    );
    add(
        "Blue wall",
        [6.2, 3.5, -9.],
        [0.2, 7., 12.],
        0x277296,
        stone,
    );
    add(
        "Back wall",
        [0., 3.5, -14.5],
        [12.4, 7., 0.3],
        0xc8bcac,
        stone,
    );
    for x in [-5.7f64, 5.7] {
        for i in 0..7 {
            add(
                "Wall fin",
                [x * 0.72 + x.signum() * i as f64 * 0.31, 3.5, -14.14],
                [0.14, 7., 0.42],
                black,
                stone,
            );
        }
    }
    add(
        "Sunken panel",
        [0., 3.2, -14.1],
        [6.5, 6.4, 0.5],
        0x253642,
        stone,
    );
    let glow = Finish {
        emission: 4.,
        ..stone
    };
    for x in [-3.32, 3.32] {
        add(
            "Edge light",
            [x, 3.1, -13.95],
            [0.055, 6.2, 0.1],
            0xffc789,
            glow,
        );
    }
    for i in 0..11 {
        add(
            "Skylight beam",
            [-6. + 1.2 * i as f64, 6.5, -9.],
            [0.38, 0.36, 11.],
            black,
            stone,
        );
    }
    add(
        "Softbox",
        [0., 5.8, -7.2],
        [2., 0.08, 2.],
        0xfff7dc,
        Finish {
            light: Kind::Area,
            power: 75.,
            kelvin: 4100,
            emission: 4.,
            ..stone
        },
    );
    scene
}
