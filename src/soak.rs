//! Run explicitly with cargo test --release soak -- --ignored --nocapture.
//! OW_SOAK_SECONDS controls duration. Four sampled frames per second keep this light.
use super::*;
#[test]
#[ignore = "sustained scene and drive stress test"]
fn soak() {
    let seconds = std::env::var("OW_SOAK_SECONDS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(4)
        .clamp(1, 3600);
    let root = std::env::temp_dir().join(format!(
        "openworld-soak-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    starter::seed(&root).unwrap();
    let mut app = Studio::new(Scene::default());
    app.lib = Library::scan(&root);
    assert!(app.lib.errors.is_empty());
    app.act(Action::Demo);
    let mut drive = Drive::new(0.);
    let mut frames = 0usize;
    let mut total = 0.;
    let mut max = 0f64;
    let mut limits = 0;
    let mut transitions = 0usize;
    let begin = Instant::now();
    while begin.elapsed().as_secs() < seconds {
        let start = Instant::now();
        if frames.is_multiple_of(80) {
            let path = root.join("roundtrip.json");
            save(&app.scene, path.to_str().unwrap()).unwrap();
            let back = load(path.to_str().unwrap()).unwrap();
            assert_eq!(app.scene, back);
            let lib = Library::scan(&root);
            assert_eq!(lib.ids, app.lib.ids);
            app.lib = lib;
        }
        let dim = [(800, 450), (960, 540), (1280, 720), (701, 397)][(frames / 29) % 4];
        let play = frames % 100 < 50;
        if frames.is_multiple_of(100) {
            transitions += drive.transitions;
            drive = Drive::new(0.)
        }
        for _ in 0..15 {
            drive.step(
                &Input {
                    throttle: 1.,
                    steering: 0.,
                },
                &app.scene,
            );
        }
        let angle = frames as f64 * 0.04;
        let view = if play {
            (drive.position, drive.yaw, 18.)
        } else {
            ([0., 3., -16.], angle, 14. + 6. * angle.sin())
        };
        app.frame.perspective = frames % 120 < 75;
        let t = Instant::now();
        app.frame.scene(
            dim,
            &app.scene,
            &app.lib,
            view,
            Some(frames % app.scene.objects.len()),
            play.then_some(&drive),
        );
        let elapsed = t.elapsed().as_secs_f64() * 1000.;
        assert_eq!(app.frame.rgb.len(), dim.0 * dim.1);
        assert!(
            app.frame
                .ids
                .iter()
                .all(|id| *id as usize <= app.scene.objects.len())
        );
        assert!(drive.position.iter().all(|v| v.is_finite()));
        assert_eq!(drive.tiles.len(), 25);
        limits += app.frame.limited as usize;
        max = max.max(elapsed);
        total += elapsed;
        frames += 1;
        if frames.is_multiple_of(240) {
            println!(
                "{}s / {frames} frames / {:.2} ms avg / {limits} limited",
                begin.elapsed().as_secs(),
                total / frames as f64
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(250).saturating_sub(start.elapsed()));
    }
    println!(
        "{frames} frames, {} tile crossings, {limits} limited, avg {:.2} ms, max {max:.2} ms",
        transitions + drive.transitions,
        total / frames as f64
    );
    assert_eq!(limits, 0);
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(windows)]
#[test]
#[ignore = "measure in isolated process to avoid unrelated thread handles"]
fn scene_handles() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn GetProcessHandleCount(process: *mut std::ffi::c_void, count: *mut u32) -> i32;
    }
    fn handles() -> u32 {
        let mut value = 0;
        // SAFETY: pseudo-handle belongs to this process and value is writable.
        assert_ne!(
            unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut value) },
            0
        );
        value
    }
    let mut app = Studio::new(Scene::default());
    let mut cycle = || {
        for action in [
            Action::Bay,
            Action::Play,
            Action::Play,
            Action::Playground,
            Action::Play,
            Action::Play,
            Action::Lab,
        ] {
            app.act(action);
        }
        assert!(app.runtime.is_none());
    };
    for _ in 0..32 {
        cycle();
    }
    let before = handles();
    for _ in 0..1000 {
        cycle();
    }
    let after = handles();
    println!("1000 scene cycles, Windows process handles {before} -> {after}");
    assert!(after <= before + 2);
}
