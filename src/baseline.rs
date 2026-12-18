use super::*;
use sha2::{Digest, Sha256};
#[test]
fn baseline_scenes() {
    let root = Path::new("target/evidence");
    let assets = root.join("fixtures");
    starter::seed(&assets).unwrap();
    let lib = Library::scan(&assets);
    assert_eq!(lib.items.len(), 6);
    let mut thumbs = Vec::new();
    for it in &lib.items {
        assert_eq!(it.preview.len(), render::THUMB.pow(2));
        let mut hash = Sha256::new();
        for p in it.preview.iter() {
            hash.update(p.to_le_bytes());
        }
        thumbs.push((it.name.clone(), format!("{:x}", hash.finalize())));
    }
    fs::write(
        root.join("thumbnails.json"),
        serde_json::to_vec_pretty(&thumbs).unwrap(),
    )
    .unwrap();
    let mut blank = Studio::new(Scene::default());
    blank.act(Action::Blank);
    for (name, scene, count) in [
        ("blank", blank.scene, 0),
        ("demo", levels::demo(&lib), 26),
        ("city", levels::district(&lib), 260),
    ] {
        assert_eq!(scene.objects.len(), count);
        let path = root.join(format!("{name}.json"));
        save(&scene, path.to_str().unwrap()).unwrap();
        let copy = load(path.to_str().unwrap()).unwrap();
        assert_eq!(scene, copy);
        package::dependencies(&copy, &lib).unwrap();
        let mut app = Studio::new(copy);
        if count > 0 {
            let o = &scene.objects[0];
            assert_eq!(o.id, 1);
            assert_eq!(o.position, [-10., 2.6, -13.]);
            app.act(Action::Select(0));
            app.act(Action::Edit(0, 1.));
            assert_ne!(app.scene, scene);
            app.act(Action::Undo);
            assert_eq!(app.scene, scene);
        }
        app.act(Action::Play);
        assert!(app.runtime.is_some());
        app.act(Action::Play);
        assert_eq!(app.scene, scene);
    }
    let mut bad = Scene::default();
    bad.objects[0].asset = Some("missing".into());
    assert!(package::dependencies(&bad, &lib).is_err());
    for ext in ["obj", "glb", "fbx", "png"] {
        assert!(assets::parse(ext, b"broken").is_err());
    }
}

#[test]
fn copied_project_round_trip() {
    let Some(root) = std::env::var_os("RIDGELINE_TEST_COPY") else {
        return;
    };
    let root = Path::new(&root);
    let scene = load(root.join(PATH).to_str().unwrap()).unwrap();
    let lib = Library::scan(&root.join(assets::ROOT));
    package::dependencies(&scene, &lib).unwrap();
    let mut a = Studio::new(scene.clone());
    a.act(Action::Add);
    a.act(Action::Undo);
    assert_eq!(a.scene, scene);
    a.act(Action::Play);
    a.act(Action::Play);
    let out = format!("target/private-check/{}/roundtrip.json", std::process::id());
    save(&a.scene, &out).unwrap();
    assert_eq!(load(&out).unwrap(), scene);
}

#[cfg(windows)]
#[test]
fn gpu_demo_parity() {
    let root = Path::new("target/gpu-check/assets");
    starter::seed(root).unwrap();
    let lib = Library::scan(root);
    let mut cpu = render::Frame::editor();
    let mut gpu = render::Frame::editor();
    gpu.set_gpu(true);
    if !gpu.gpu_active() {
        println!("No hardware backend: {:?}", gpu.backend_error);
        assert!(std::env::var_os("RIDGELINE_REQUIRE_GPU").is_none());
        return;
    }
    for scene in [
        levels::demo(&lib),
        levels::district(&lib),
        openworld_engine::bay::scene(),
    ] {
        let rt = Runtime::new(&scene);
        for play in [false, true] {
            let mut times = [Vec::new(), Vec::new()];
            for n in 0..21 {
                let size = match n {
                    0 => (640, 360),
                    1 => (960, 540),
                    _ => (1280, 720),
                };
                let view = if play {
                    ([0., 0.55, 0.], 0., 24.)
                } else {
                    ([0., 3., -16.], 0.3 + (n % 16) as f64 * 0.02, 24.)
                };
                for (i, f) in [&mut cpu, &mut gpu].into_iter().enumerate() {
                    let now = Instant::now();
                    f.scene(
                        size,
                        &scene,
                        &lib,
                        view,
                        (!play).then_some(0),
                        if play { rt.car.as_ref() } else { None },
                    );
                    if n > 2 {
                        times[i].push(now.elapsed().as_secs_f64() * 1000.);
                    }
                }
                assert!(gpu.gpu_active(), "{:?}", gpu.backend_error);
                let pixels = cpu.rgb.len();
                let changed = cpu.ids.iter().zip(&gpu.ids).filter(|(l, r)| l != r).count();
                let colors = cpu.rgb.iter().zip(&gpu.rgb).filter(|(l, r)| l != r).count();
                assert!(changed < pixels / 1000, "{changed} ID differences");
                assert!(colors < pixels / 100, "{colors} color differences");
            }
            for t in &mut times {
                t.sort_by(f64::total_cmp);
            }
            println!(
                "{} objects play={play} 1280x720 CPU {:.2} ms D3D11 {:.2} ms",
                scene.objects.len(),
                times[0][9],
                times[1][9]
            );
        }
    }
    gpu.set_gpu(false);
    assert!(!gpu.gpu_active());
}

#[test]
fn material_lab_checks() {
    let mut scene = levels::lab();
    scene.validate().unwrap();
    let mut decoded: Scene = serde_json::from_slice(&serde_json::to_vec(&scene).unwrap()).unwrap();
    assert_eq!(decoded, scene);
    assert!(decoded.migrate(1).is_err());
    let mut cpu = render::Frame::editor();
    let lib = Library::default();
    let draw = |f: &mut render::Frame, scene: &Scene| {
        f.scene(
            (720, 420),
            scene,
            &lib,
            ([0., 1.4, -16.], 0., 29.),
            None,
            None,
        )
    };
    draw(&mut cpu, &scene);
    let first = cpu.rgb.clone();
    #[cfg(windows)]
    {
        let mut gpu = render::Frame::editor();
        gpu.set_gpu(true);
        if gpu.gpu_active() {
            draw(&mut gpu, &scene);
            assert!(gpu.gpu_active());
            let delta = first.iter().zip(&gpu.rgb).filter(|(a, b)| a != b).count();
            assert!(delta < first.len() / 100, "{delta} pixels");
        } else {
            assert!(std::env::var_os("RIDGELINE_REQUIRE_GPU").is_none());
        }
    }
    scene.objects[29].position[0] = 0.;
    draw(&mut cpu, &scene);
    assert!(first.iter().zip(&cpu.rgb).filter(|(a, b)| a != b).count() > 5000);
    scene.objects[0].surface.pbr.as_mut().unwrap().metallic = 2.;
    assert!(scene.validate().is_err());
}

#[test]
fn lighting_captures() {
    use openworld_engine::lighting::{Finish, Kind};
    let mut f = render::Frame::editor();
    let mut lab = levels::lab();
    let mut room = lab.clone();
    room.objects.retain(|o| o.id >= 15);
    for (id, pos, scale) in [
        (51, [0., 3., -17.], [20., 6., 0.2]),
        (52, [-9., 3., -10.], [0.2, 6., 14.]),
        (53, [9., 3., -10.], [0.2, 6., 14.]),
    ] {
        let mut wall = Scene::default().objects.remove(0);
        wall.id = id;
        wall.position = pos;
        wall.scale = scale;
        wall.surface.pbr = Some(Finish::default());
        room.objects.push(wall);
    }
    room.objects[14].surface.pbr.as_mut().unwrap().light = Kind::Area;
    room.objects[15].surface.pbr.as_mut().unwrap().light = Kind::Spot;
    lab.objects[28].surface.pbr.as_mut().unwrap().light = Kind::Sun;
    lab.objects[28].surface.pbr.as_mut().unwrap().power = 1.;
    let lib = Library::default();
    let dir = Path::new("target/evidence");
    fs::create_dir_all(dir).unwrap();
    for (name, scene, view, angle, zoom) in [
        ("indoor", room, [0., 2., -13.], 0.07, 42.),
        ("outdoor", lab, [0., 1., -16.], 0.22, 38.),
    ] {
        scene.validate().unwrap();
        f.pitch = Some(if name == "indoor" { 0.25 } else { 0.78 });
        f.scene((960, 540), &scene, &lib, (view, angle, zoom), None, None);
        assert!(!f.limited && f.visible >= 12);
        let bytes: Vec<u8> = f.rgb.iter().flat_map(|x| x.to_le_bytes()).collect();
        fs::write(dir.join(format!("{name}.bgra")), bytes).unwrap();
    }
}
#[test]
fn edit_surface_in_editor() {
    let mut a = Studio::new(Scene::default());
    a.act(Action::Lab);
    a.act(Action::Field(Field::Number(13)));
    for c in "0.66".chars() {
        a.type_char(c);
    }
    a.type_char('\r');
    assert_eq!(a.scene.objects[a.sel].surface.pbr.unwrap().roughness, 0.66);
    a.act(Action::CycleLamp);
    a.act(Action::Address);
    a.act(Action::Alpha);
    let m = a.scene.objects[a.sel].surface.pbr.unwrap();
    assert!(m.clamp && m.opaque);
    a.act(Action::Undo);
    assert!(!a.scene.objects[a.sel].surface.pbr.unwrap().opaque);
    let old = a.scene.clone();
    a.act(Action::Play);
    a.act(Action::Play);
    assert_eq!(a.scene, old);
}

#[cfg(windows)]
#[test]
fn gpu_timestamp_report() {
    let mut f = render::Frame::editor();
    f.set_gpu(true);
    if !f.gpu_active() {
        return;
    }
    let root = Path::new("target/timestamp-assets");
    starter::seed(root).unwrap();
    let lib = Library::scan(root);
    assert!(lib.items.len() >= 6);
    let mut report = String::from(
        "960x540 median of 12 frames after three warmups. GPU Dispatch only, host includes readback.\n",
    );
    for (name, scene) in [
        ("Material Lab", levels::lab()),
        ("City Run", levels::district(&lib)),
    ] {
        let mut software = render::Frame::editor();
        let mut cpu = vec![];
        let mut gpu = vec![];
        let mut host = vec![];
        for frame in 0..15 {
            let begin = Instant::now();
            software.scene(
                (960, 540),
                &scene,
                &lib,
                ([0., 1.4, -16.], 0., 29.),
                None,
                None,
            );
            if frame >= 3 {
                cpu.push(begin.elapsed().as_secs_f64() * 1000.);
            }
            let start = Instant::now();
            f.scene(
                (960, 540),
                &scene,
                &lib,
                ([0., 1.4, -16.], 0., 29.),
                None,
                None,
            );
            assert!(f.gpu_active());
            if frame >= 3 {
                host.push(start.elapsed().as_secs_f64() * 1000.);
                if let Some(t) = f.dispatch_ms() {
                    assert!(t.is_finite() && t >= 0.);
                    gpu.push(t);
                }
            }
        }
        cpu.sort_by(f64::total_cmp);
        gpu.sort_by(f64::total_cmp);
        host.sort_by(f64::total_cmp);
        let median = |v: &[f64]| {
            if v.is_empty() {
                "unavailable".into()
            } else {
                format!("{:.3} ms", (v[v.len() / 2] + v[(v.len() - 1) / 2]) / 2.)
            }
        };
        report.push_str(&format!(
            "{name}: GPU {} ({} samples), host {}, CPU {}\n",
            median(&gpu),
            gpu.len(),
            median(&host),
            median(&cpu)
        ));
    }
    fs::create_dir_all("target/evidence").unwrap();
    fs::write("target/evidence/gpu-012.txt", report).unwrap();
}

#[cfg(windows)]
#[test]
fn textured_pbr_matches_cpu() {
    let root = Path::new("target/lit-assets");
    starter::seed(root).unwrap();
    let lib = Library::scan(root);
    let mut s = levels::demo(&lib);
    s.version = 2;
    let mut gpu = render::Frame::editor();
    gpu.set_gpu(true);
    if !gpu.gpu_active() {
        return;
    }
    let mut cpu = render::Frame::editor();
    for clamp in [true, false] {
        for o in &mut s.objects {
            o.surface.pbr = Some(openworld_engine::lighting::Finish {
                clamp,
                opaque: clamp,
                metallic: 0.35,
                ..Default::default()
            });
        }
        for f in [&mut gpu, &mut cpu] {
            f.scene(
                (640, 360),
                &s,
                &lib,
                ([0., 3., -16.], 0.3, 18.),
                Some(0),
                None,
            );
        }
        assert!(gpu.gpu_active());
        assert!(cpu.ids.iter().zip(&gpu.ids).filter(|(a, b)| a != b).count() < 230);
        assert!(cpu.rgb.iter().zip(&gpu.rgb).filter(|(a, b)| a != b).count() < 2304);
    }
}

#[test]
fn graph_roundtrip_undo_and_invalid_edit() {
    let mut a = Studio::new(Scene::default());
    for i in 0..4 {
        a.act(Action::GraphEdit(i));
        let original = a.scene.clone();
        a.act(Action::GraphEdit(4));
        assert_ne!(a.scene, original);
        a.act(Action::Undo);
        assert_eq!(a.scene, original);
        a.act(Action::GraphEdit(8));
        assert_eq!(a.scene, original);
        assert!(a.status.contains("Node"));
        let decoded: Scene =
            serde_json::from_slice(&serde_json::to_vec(&a.scene).unwrap()).unwrap();
        assert_eq!(decoded, original);
        let mut reopened = Studio::new(decoded);
        reopened.act(Action::GraphEdit(4));
        let decoded = reopened.scene.clone();
        assert_ne!(decoded, original);
        let preview = decoded.objects[0]
            .surface
            .graph
            .as_ref()
            .unwrap()
            .bake()
            .unwrap();
        reopened.act(Action::GraphEdit(8));
        assert!(reopened.status.contains("Node"));
        assert_eq!(
            preview.rgb,
            reopened.scene.objects[0]
                .surface
                .graph
                .as_ref()
                .unwrap()
                .bake()
                .unwrap()
                .rgb
        );
        decoded.validate().unwrap();
        let dir = Path::new("target/graph-export");
        fs::create_dir_all(dir).unwrap();
        let root = dir.join(format!(
            "{}-{}-{i}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        package::export(&decoded, &a.lib, &root, &std::env::current_exe().unwrap()).unwrap();
        assert_eq!(load(root.join(PATH).to_str().unwrap()).unwrap(), decoded);
        fs::remove_dir_all(root).unwrap();
    }
}
#[test]
fn family_undo_and_views() {
    let mut s = Scene::default();
    s.version = 2;
    s.objects = (1..=100)
        .map(|id| {
            let mut o = s.objects[0].clone();
            o.id = id;
            o.parent = (id > 1).then_some(id - 1);
            o
        })
        .collect();
    let mut a = Studio::new(s.clone());
    a.act(Action::Family(1));
    assert!(a.scene.objects.iter().all(|o| o.position[0] == -8.5));
    a.act(Action::Undo);
    assert_eq!(a.scene, s);
    for i in 0..6 {
        a.act(Action::AxisView(i));
        assert!(!a.frame.perspective);
    }
}
#[test]
fn failed_refresh_keeps_valid_library() {
    let mut a = Studio::new(Scene::default());
    let root = Path::new("target/retain-assets");
    starter::seed(root).unwrap();
    a.lib = Library::scan(root);
    let id = a.lib.items[0].id.clone();
    a.loading = Some(std::thread::spawn(|| Library {
        errors: vec!["decode failed".into()],
        ..Default::default()
    }));
    while a.loading.is_some() {
        a.poll();
        std::thread::yield_now();
    }
    assert!(a.lib.get(&id).is_some());
}

#[test]
fn protected_group_edits() {
    use Action::*;
    let mut a = Studio::new(Scene::default());
    a.act(Mark);
    a.act(Select(1));
    a.act(LockObject);
    a.act(Mark);
    let locked = a.scene.objects[1].clone();
    a.act(Delete);
    assert_eq!(a.scene.objects[1], locked);
    a.begin_drag(2, 2, None);
    assert!(a.drag.is_none());
    a.act(Select(2));
    let old = a.scene.clone();
    a.act(Edit(0, 1.));
    assert_ne!(a.scene.objects[0], old.objects[0]);
    assert_ne!(a.scene.objects[2], old.objects[2]);
    assert_eq!(a.scene.objects[1], locked);
    a.act(Undo);
    assert_eq!(a.scene, old);
    a.act(Align(2));
    assert_eq!(
        a.scene.objects[0].position[2],
        a.scene.objects[2].position[2]
    );
    a.act(ClearMarks);
    a.act(Isolate);
    assert!(a.scene.objects[0].surface.hidden);
    a.act(Select(0));
    let before = a.scene.clone();
    a.act(Delete);
    assert_eq!(a.scene, before);
    a.act(ShowAll);
    assert!(!a.scene.objects[0].surface.hidden);
}
#[test]
fn incremental_assets() {
    let root = std::env::temp_dir().join(format!("ridge-cache-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3";
    fs::write(root.join("a.obj"), obj).unwrap();
    let first = Library::scan(&root);
    fs::rename(root.join("a.obj"), root.join("b.obj")).unwrap();
    fs::write(root.join("c.obj"), obj).unwrap();
    let next = Library::rescan(&root, || false, first.items.clone());
    assert_eq!((next.reused, next.duplicates), (1, 1));
    assert!(std::sync::Arc::ptr_eq(
        &first.items[0].data,
        &next.items[0].data
    ));
    fs::write(root.join("c.obj"), format!("{obj}\n#changed")).unwrap();
    let last = Library::rescan(&root, || false, next.items);
    assert_eq!((last.reused, last.items.len()), (1, 2));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn custom_graph_edit_and_rejection() {
    let mut a = Studio::new(Scene::default());
    a.act(Action::GraphEdit(1));
    let old = a.scene.clone();
    a.act(Action::Field(Field::Wiring));
    a.text = "u3 o0".into();
    a.type_char('\r');
    assert_eq!(a.scene, old);
    assert!(a.status.contains("Node"));
    a.text = "u3 c0 #00ff00 #0000ff m2,3,1 n0 m3,4,5 o6".into();
    a.type_char('\r');
    assert_ne!(a.scene, old);
    a.scene.validate().unwrap();
    a.act(Action::Undo);
    assert_eq!(a.scene, old);
}
#[test]
fn inset_select_and_hidden_picking() {
    let mut a = Studio::new(Scene::default());
    a.act(Action::Inset);
    let f = a.inset.as_mut().unwrap();
    f.perspective = false;
    f.pitch = Some(1.569);
    let view = ([0., 0., -16.], 0., 3.);
    f.scene((232, 144), &a.scene, &a.lib, view, Some(0), None);
    let pixel = f.ids.iter().position(|&id| id == 2).unwrap();
    a.buttons
        .push((rect(a.left + 12, a.top + 38, 232, 144), Action::InsetPick));
    a.click(
        a.left + 12 + (pixel % 232) as i32,
        a.top + 38 + (pixel / 232) as i32,
    );
    assert_eq!(a.sel, 1);
    a.act(Action::HideObject);
    let f = a.inset.as_mut().unwrap();
    f.scene((232, 144), &a.scene, &a.lib, view, Some(1), None);
    assert!(!f.ids.contains(&2));
    f.scene((232, 144), &a.scene, &a.lib, view, None, None);
    assert!(f.ids.contains(&2));
}

#[test]
fn normal_map_export_and_material_undo() {
    let root = std::env::temp_dir().join(format!("ridge-normal-{}", std::process::id()));
    let assets = root.join("input");
    starter::seed(&assets).unwrap();
    let mut a = Studio::new(Scene::default());
    a.lib = Library::scan(&assets);
    let i = a
        .lib
        .items
        .iter()
        .position(|v| matches!(*v.data, Data::Image(_)))
        .unwrap();
    a.act(Action::Normal(Some(i)));
    a.act(Action::Coat);
    a.act(Action::Anisotropic);
    let m = a.scene.objects[0].surface.pbr.unwrap();
    assert!(m.coat && m.anisotropic);
    a.act(Action::Undo);
    assert!(!a.scene.objects[0].surface.pbr.unwrap().anisotropic);
    let out = root.join("test");
    package::export(&a.scene, &a.lib, &out, &std::env::current_exe().unwrap()).unwrap();
    let lib = Library::scan(&out.join(assets::ROOT));
    let restored = load(out.join(PATH).to_str().unwrap()).unwrap();
    assert_eq!(restored, a.scene);
    assert_eq!(package::dependencies(&restored, &lib).unwrap().len(), 1);
    a.act(Action::Normal(None));
    assert!(a.scene.objects[0].surface.normal.is_none());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn camera_wall_and_surface_snap() {
    let mut a = Studio::new(Scene::default());
    a.scene.objects.truncate(2);
    a.scene.objects[0].position = [0., 10., 0.];
    a.scene.objects[0].scale = [2.; 3];
    a.scene.objects[1].position = [0., 1., 0.];
    a.scene.objects[1].scale = [4., 2., 0.1];
    a.act(Action::GroundSnap);
    assert_eq!(a.scene.objects[0].position[1], 3.);
    a.perf.output = (800, 400);
    a.zoom = 50.;
    a.center = [0., 1.5, -5.];
    a.angle = 0.;
    a.fly.pitch = 0.;
    a.layout.collide = true;
    a.flight_step(0., 1., 0., 1., false);
    assert!(a.center[2] + 10. > 0.2 && a.center[2] + 10. < 0.3);
}

#[test]
fn shadow_comparison() {
    let mut a = Studio::new(levels::lab());
    let mut cpu = render::Frame::editor();
    let mut gpu = render::Frame::editor();
    #[cfg(windows)]
    gpu.set_gpu(true);
    let size = (960, 540);
    let view = ([0., 0.7, -16.], -0.5, 33.);
    let mut before = vec![];
    for enabled in [false, true] {
        if enabled {
            a.act(Action::SunShadows);
        }
        assert_eq!(a.scene.game.sun_shadows, enabled);
        let data = serde_json::to_vec(&a.scene).unwrap();
        let scene: Scene = serde_json::from_slice(&data).unwrap();
        assert_eq!(scene.game.sun_shadows, enabled);
        for f in [&mut cpu, &mut gpu] {
            f.scene(size, &scene, &a.lib, view, Some(0), None);
            assert!(!f.shadow_overflow);
        }
        if cfg!(windows) && std::env::var_os("RIDGELINE_REQUIRE_GPU").is_some() {
            assert!(gpu.gpu_active());
        }
        assert!(cpu.ids.iter().zip(&gpu.ids).filter(|(a, b)| a != b).count() < 520);
        assert!(cpu.rgb.iter().zip(&gpu.rgb).filter(|(a, b)| a != b).count() < 5184);
        if enabled {
            assert!(cpu.rgb.iter().zip(&before).filter(|(a, b)| a != b).count() > 1500);
        }
        before = cpu.rgb.clone();
        fs::create_dir_all("target/evidence").unwrap();
        fs::write(
            format!("target/evidence/shadows-{enabled}.bgra"),
            cpu.rgb
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap();
    }
    a.act(Action::Undo);
    assert!(!a.scene.game.sun_shadows);
}

#[test]
fn courier_editor_camera_and_restart() {
    let mut a = Studio::new(Scene::default());
    a.act(Action::Courier);
    let original = a.scene.clone();
    a.act(Action::Play);
    a.perf.output = (960, 540);
    a.right_press(320, 210);
    a.look(450, 240);
    a.wheel(250, true);
    let r = a.runtime.as_ref().unwrap().street().unwrap();
    assert!(r.yaw > 0.5 && r.pitch > 0.2 && r.zoom < 1.);
    a.act(Action::Pause);
    a.look(470, 270);
    assert_eq!(a.runtime.as_ref().unwrap().street().unwrap().yaw, 0.65);
    a.act(Action::Restart);
    assert_eq!(a.runtime.as_ref().unwrap().street().unwrap().yaw, 0.);
    a.act(Action::Play);
    assert_eq!(a.scene, original);
    assert!(a.fly.anchor.is_none());
}

#[test]
fn gallery_bake_and_capture() {
    use render::gi::{self, View, World};
    let mut s = levels::gallery();
    s.validate().unwrap();
    s.game.live_gi = false;
    let lib = Library::default();
    let mut f = render::Frame::editor();
    let view = View {
        target: [0., 2.15, -10.],
        yaw: 0.,
        pitch: 0.19,
        distance: 13.6,
        ev: 0.,
    };
    f.pitch = Some(view.pitch);
    let draw = |f: &mut render::Frame, scene: &Scene| {
        f.scene(
            (640, 360),
            scene,
            &lib,
            (view.target, view.yaw, 450. / view.distance),
            None,
            None,
        )
    };
    draw(&mut f, &s);
    let direct = f.rgb.clone();
    let ids = f.ids.clone();
    let start = Instant::now();
    let volume = gi::bake(&s, &lib).unwrap();
    let ms = start.elapsed().as_secs_f64() * 1000.;
    let bytes = serde_json::to_vec(&volume).unwrap().len();
    s.irradiance = Some(volume);
    draw(&mut f, &s);
    assert_eq!(f.gi.reflection_count(), 2);
    let before_save = f.rgb.clone();
    f.edge_aa = Some(false);
    draw(&mut f, &s);
    assert_eq!(ids, f.ids);
    assert_ne!(before_save, f.rgb);
    f.edge_aa = None;
    let s: Scene = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    s.validate().unwrap();
    draw(&mut f, &s);
    assert_eq!(f.ids, ids);
    assert_ne!(direct, f.rgb);
    assert_eq!(before_save, f.rgb);
    #[cfg(windows)]
    if std::env::var_os("RIDGELINE_REQUIRE_GPU").is_some() {
        let mut gpu = render::Frame::editor();
        gpu.set_gpu(true);
        gpu.pitch = Some(view.pitch);
        draw(&mut gpu, &s);
        assert!(gpu.gpu_active());
        let mismatch = f.ids.iter().zip(&gpu.ids).filter(|(a, b)| a != b).count();
        let difference = f.rgb.iter().zip(&gpu.rgb).filter(|(a, b)| a != b).count();
        assert!(mismatch < ids.len() / 1000, "{mismatch} id differences");
        assert!(
            difference < ids.len() / 100,
            "{difference} color differences"
        );
    }
    let world = World::build(&s, &lib, true).unwrap();
    let preview = world.path_png(view, (64, 36), 2).unwrap();
    assert_eq!(preview, world.path_png(view, (64, 36), 2).unwrap());
    if let Some(dir) = std::env::var_os("RIDGELINE_GALLERY") {
        let dir = Path::new(&dir);
        fs::create_dir_all(dir).unwrap();
        fs::write(
            dir.join("direct.bgra"),
            direct
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        fs::write(
            dir.join("baked.bgra"),
            f.rgb
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let mut unlit = s.clone();
        unlit.irradiance = None;
        let mut report = format!(
            "640x360 CPU, {} triangles, {} bytes JSON, bake {:.2} ms\n",
            world.triangles(),
            bytes,
            ms
        );
        for (name, scene) in [("direct", &unlit), ("baked", &s)] {
            draw(&mut f, scene);
            let mut times = vec![];
            for _ in 0..31 {
                let t = Instant::now();
                draw(&mut f, scene);
                times.push(t.elapsed().as_secs_f64() * 1000.);
            }
            times.sort_by(f64::total_cmp);
            report += &format!(
                "{name} median {:.3} ms, p95 {:.3} ms, host buffers {} bytes\n",
                times[15],
                times[29],
                f.allocated_bytes()
            );
        }
        if std::env::var_os("RIDGELINE_REQUIRE_GPU").is_some() {
            let mut measure = |name: &str, scene:&Scene| {
                let mut g = render::Frame::editor();
                g.pitch = Some(view.pitch);
                g.set_gpu(true);
                for _ in 0..5 { draw(&mut g,scene); }
                let mut times = Vec::new();
                let mut shader = Vec::new();
                for _ in 0..61 {
                    let t = Instant::now();
                    draw(&mut g, scene);
                    times.push(t.elapsed().as_secs_f64()*1000.);
                    if let Some(ms) = g.dispatch_ms() { shader.push(ms); }
                }
                assert!(g.gpu_active());
                times.sort_by(f64::total_cmp);
                shader.sort_by(f64::total_cmp);
                report += &format!("D3D11 {name} incl readback p50 {:.3} ms p95 {:.3} ms p99 {:.3} ms, {} bytes, GPU median {:?} ms\n",times[30],times[57],times[60],g.readback_bytes(),shader.get(shader.len()/2));
            };
            measure("baked",&s);
        }
        let mut detail = render::Frame::editor();
        detail.pitch = Some(view.pitch);
        detail.scene(
            (1280, 720),
            &s,
            &lib,
            (view.target, view.yaw, 900. / view.distance),
            None,
            None,
        );
        assert!(!detail.limited);
        fs::write(
            dir.join("detail.bgra"),
            detail
                .rgb
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        fs::write(
            dir.join("gallery.json"),
            serde_json::to_vec_pretty(&s).unwrap(),
        )
        .unwrap();
        fs::write(dir.join("timing.txt"), &report).unwrap();
        println!("{report}");
        if std::env::var_os("RIDGELINE_SKIP_STILL").is_some() {
            return;
        }
        fs::write(
            dir.join("path.png"),
            world.path_png(view, (960, 540), 16).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn lighting_controls_leave_the_scene_clean() {
    let mut a = Studio::new(levels::gallery());
    let original = a.scene.clone();
    a.text = "edge aa".into();
    for state in [Some(false), Some(true), None] {
        let action = a.commands()[0].1;
        a.act(action);
        assert_eq!(a.frame.edge_aa, state);
        assert_eq!(a.scene, original);
        assert!(a.history.is_empty() && !a.dirty);
    }
}
