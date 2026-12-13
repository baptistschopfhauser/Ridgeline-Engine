use super::*;
use std::path::PathBuf;
/// Choose a project once at launch so native file pickers cannot change it.
fn project_root(exe: &Path) -> io::Result<PathBuf> {
    let dir = exe.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let root = dir
        .ancestors()
        .nth(2)
        .filter(|p| {
            p.join("Cargo.toml").is_file()
                && (dir == p.join("target/release") || dir == p.join("target/debug"))
                && exe.file_stem().is_some_and(|s| s == "openworld-engine")
        })
        .unwrap_or(dir);
    Ok(root.to_path_buf())
}
pub fn start() -> io::Result<bool> {
    let exe = std::env::current_exe()?;
    let mut root = project_root(&exe)?;
    let invocation = std::env::current_dir()?;
    if root.join("player.mode").is_file() {
        std::env::set_current_dir(root)?;
        if !Path::new(PATH).is_file() {
            return Err(io::Error::other(
                "Player is missing project-data/scene.json",
            ));
        }
        return Ok(true);
    }
    let mut args = std::env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "--project") {
        args.next();
        let path = args
            .next()
            .ok_or(io::Error::other("Missing --project directory"))?;
        root = invocation.join(path);
        fs::create_dir_all(&root)?;
        if root.join("player.mode").exists() {
            return Err(io::Error::other(
                "Choose a project folder outside the Player build",
            ));
        }
    }
    std::env::set_current_dir(&root)?;
    while args.peek().is_some_and(|x| x == "--cpu" || x == "--gpu") {
        args.next();
    }
    let Some(flag) = args.next() else {
        return Ok(true);
    };
    let scene_path = if flag == "--build-b" || flag == "--validate-b" || flag == "--recover-b" {
        workspace::ALT
    } else {
        PATH
    };
    if flag == "--build" || flag == "--build-demo" || flag == "--build-b" {
        let name = package::headless(flag == "--build-demo", scene_path)?;
        println!("{}", root.join(name).display());
        return Ok(false);
    }
    if flag == "--build-courier" {
        package::build(&openworld_engine::courier::scene(), &Library::default())?;
        return Ok(false);
    }
    if flag == "--build-bay" {
        package::build(&openworld_engine::bay::scene(), &Library::default())?;
        return Ok(false);
    }
    if flag == "--build-lab" {
        let folder = package::build(&levels::lab(), &Library::default())?;
        println!("{}", root.join(folder).display());
        return Ok(false);
    }
    if flag == "--simulate" {
        let scene = load(PATH)?;
        let mut runtime = Runtime::new(&scene);
        for _ in 0..600 {
            runtime.step(
                &Input {
                    throttle: 0.,
                    steering: 0.,
                },
                0.,
            );
        }
        runtime.scene().validate()?;
        println!("{} ticks, {} pickups", runtime.steps, runtime.collected);
        return Ok(false);
    }
    if flag == "--import" {
        let mut errors = vec![];
        if args.peek().is_none() {
            return Err(io::Error::other("Missing --import file paths"));
        }
        for src in args {
            let path = invocation.join(src);
            if let Err(e) = assets::import(&path) {
                errors.push(format!("{}: {e}", path.display()))
            }
        }
        if !errors.is_empty() {
            return Err(io::Error::other(errors.join("\n")));
        }
        return Ok(false);
    }
    if flag == "--recover" || flag == "--recover-b" {
        recovery::restore(scene_path)?;
        return Ok(false);
    }
    if flag == "--validate" || flag == "--validate-b" {
        let lib = Library::scan(Path::new(assets::ROOT));
        let s = load(scene_path)?;
        package::dependencies(&s, &lib)?;
        if !lib.errors.is_empty() {
            return Err(io::Error::other(lib.errors.join("\n")));
        }
        println!("{} objects, {} assets", s.objects.len(), lib.items.len());
        return Ok(false);
    }
    if flag == "--smoke" {
        return Ok(true);
    }
    Err(io::Error::other(
        "Expected --project DIR, --recover, --validate, --import FILE..., --build or --build-demo",
    ))
}
pub fn smoke() -> bool {
    !cfg!(test) && std::env::args_os().any(|a| a == "--smoke")
}
#[test]
fn copied_exe_is_portable() {
    let root = std::env::current_dir().unwrap();
    for dir in ["target/stage", "target/release", "dist", "external"] {
        let exe = root.join(dir).join("Studio.exe");
        assert_eq!(project_root(&exe).unwrap(), root.join(dir));
    }
    let exe = root.join("target/release/openworld-engine.exe");
    assert_eq!(project_root(&exe).unwrap(), root)
}
