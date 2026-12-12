use super::*;
use std::io::Write;

// Write on the same volume. Never truncate a live scene or reuse another writer's file.
pub fn replace(path: &str, data: &[u8]) -> io::Result<()> {
    let tmp = format!(
        "{path}.{}.{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let mut f = fs::File::create_new(&tmp)?;
    let result = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    let result = result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn save_project(scene: &Scene, path: &str) -> io::Result<()> {
    scene.validate()?;
    match fs::read(path) {
        Ok(bytes) => {
            let previous: Scene = serde_json::from_slice(&bytes)?;
            previous.validate()?;
            if previous == *scene {
                return Ok(());
            }
            replace(&format!("{path}.bak"), &bytes)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    save(scene, path)
}

pub fn restore(path: &str) -> io::Result<Scene> {
    let backup = load(&format!("{path}.bak"))?;
    match fs::read(path) {
        Ok(raw) => {
            if serde_json::from_slice::<Scene>(&raw).is_ok_and(|s| s.validate().is_ok()) {
                return Err(io::Error::other("Refusing to overwrite a valid scene"));
            }
            let mut copy = fs::File::create_new(format!(
                "{path}.{}.damaged",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ))?;
            copy.write_all(&raw)?;
            copy.sync_all()?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    save(&backup, path)?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_roundtrip_and_corruption() {
        let root = std::env::temp_dir().join(format!("ridgeline-save-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let file = root.join("scene.json");
        let p = file.to_str().unwrap();
        let a = Scene::default();
        let mut b = a.clone();
        b.objects[0].rotation = 42.;
        save_project(&a, p).unwrap();
        save_project(&b, p).unwrap();
        save_project(&b, p).unwrap();
        assert_eq!(load(&format!("{p}.bak")).unwrap(), a);
        assert!(restore(p).is_err());
        assert_eq!(load(p).unwrap(), b);
        fs::write(p, b"truncated").unwrap();
        assert!(save_project(&a, p).is_err());
        assert_eq!(restore(p).unwrap(), a);
        assert_eq!(load(p).unwrap(), a);
        assert!(
            fs::read_dir(&root).unwrap().flatten().any(|e| e
                .path()
                .extension()
                .is_some_and(|x| x == "damaged")
                && fs::read(e.path()).unwrap() == b"truncated")
        );
        fs::remove_file(p).unwrap();
        assert_eq!(restore(p).unwrap(), a);
        fs::write(format!("{p}.bak"), b"broken").unwrap();
        fs::write(p, b"raw").unwrap();
        assert!(restore(p).is_err());
        assert_eq!(fs::read(p).unwrap(), b"raw");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn backup_failure_keeps_original() {
        let root = std::env::temp_dir().join(format!("ridgeline-block-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let file = root.join("scene.json");
        let p = file.to_str().unwrap();
        let a = Scene::default();
        save_project(&a, p).unwrap();
        fs::create_dir(format!("{p}.bak")).unwrap();
        let mut b = a.clone();
        b.objects[0].rotation = 77.;
        assert!(save_project(&b, p).is_err());
        assert_eq!(load(p).unwrap(), a);
        fs::remove_dir_all(root).unwrap();
    }
}
