use super::*;
use std::process::Command;
pub fn folder() -> io::Result<()> {
    fs::create_dir_all(assets::ROOT)?;
    Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .arg(fs::canonicalize(assets::ROOT)?)
    .spawn()?;
    Ok(())
}
pub fn headless(demo: bool) -> io::Result<String> {
    let dir = Path::new(assets::ROOT);
    if demo {
        starter::seed(dir)?
    }
    let lib = Library::scan(dir);
    let scene = if demo {
        let scene = levels::demo(&lib);
        if !scene.objects.iter().any(|o| o.asset.is_some())
            || !scene.objects.iter().any(|o| o.texture.is_some())
        {
            return Err(io::Error::other("Missing Starter assets"));
        }
        scene
    } else {
        load(PATH)?
    };
    build(&scene, &lib)
}
pub fn build(scene: &Scene, lib: &Library) -> io::Result<String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let name = format!("Builds/Player-{stamp}");
    export(scene, lib, Path::new(&name), &std::env::current_exe()?)?;
    Ok(name)
}
pub fn dependencies<'a>(
    scene: &'a Scene,
    lib: &'a Library,
) -> io::Result<std::collections::BTreeMap<&'a String, &'a assets::Item>> {
    let mut files = std::collections::BTreeMap::new();
    for obj in &scene.objects {
        for (id, model) in [(&obj.asset, true), (&obj.texture, false)] {
            if let Some(id) = id {
                let item = lib
                    .ids
                    .get(id)
                    .and_then(|i| lib.items.get(*i))
                    .ok_or_else(|| io::Error::other(format!("Missing asset on {}", obj.name)))?;
                if matches!(item.data, Data::Model(_)) != model {
                    return Err(io::Error::other("Asset type mismatch"));
                }
                files.insert(id, item);
            }
        }
    }
    Ok(files)
}
pub(super) fn export(scene: &Scene, lib: &Library, root: &Path, exe: &Path) -> io::Result<()> {
    let files = dependencies(scene, lib)?;
    scene.validate()?;
    fs::create_dir_all(root.parent().unwrap())?;
    if root.exists() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let work = root.with_extension(format!("{}.partial", std::process::id()));
    fs::create_dir(&work)?;
    let result = (|| -> io::Result<()> {
        let content = work.join(assets::ROOT);
        fs::create_dir_all(&content)?;
        for (id, item) in files {
            let dst = content.join(format!("{}.{}", id, assets::ext(&item.path)));
            assets::copy_verified(&item.path, &dst, id)?;
        }
        save(
            scene,
            work.join(PATH)
                .to_str()
                .ok_or(io::ErrorKind::InvalidInput)?,
        )?;
        fs::write(
            work.join("player.mode"),
            concat!("Ridgeline ", env!("CARGO_PKG_VERSION")),
        )?;
        fs::copy(
            exe,
            work.join(if cfg!(windows) {
                "Player.exe"
            } else {
                "Player"
            }),
        )?;
        fs::rename(&work, root)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&work);
    }
    result
}
