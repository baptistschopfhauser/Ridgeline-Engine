//! Editor-only content cache. Source files remain authoritative for packaging.
use super::{Data, HashMap, MAX, Path, dimensions, fs, io};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
const LIMIT: usize = 16 * 1024 * 1024;
type Manifest = HashMap<String, String>;
pub fn manifest(root: &Path) -> Manifest {
    let Ok(f) = fs::File::open(root.join("last-good.json")) else {
        return Manifest::new();
    };
    serde_json::from_reader(f.take(1024 * 1024)).unwrap_or_default()
}
pub(super) fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn publish(root: &Path, items: &[super::Item]) -> io::Result<()> {
    let names: Manifest = items
        .iter()
        .map(|i| (i.name.clone(), i.id.clone()))
        .collect();
    if manifest(root) == names {
        return Ok(());
    }
    atomic(&root.join("last-good.json"), &serde_json::to_vec(&names)?)
}
fn digest(id: &str, ext: &str, bytes: &[u8]) -> [u8; 32] {
    Sha256::new()
        .chain_update(id)
        .chain_update(ext)
        .chain_update(bytes)
        .finalize()
        .into()
}
fn image_ok(t: &super::Texture) -> bool {
    dimensions(t.w, t.h).is_ok() && t.rgb.len() == t.w * t.h
}
pub fn load(root: &Path, id: &str, ext: &str) -> Option<Data> {
    if !crate::valid_asset(id) {
        return None;
    }
    let file = fs::File::open(root.join(format!("{id}.{ext}.bin"))).ok()?;
    let mut bytes = Vec::new();
    file.take((LIMIT + 33) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() < 32 || bytes.len() > LIMIT + 32 {
        return None;
    }
    let (hash, payload) = bytes.split_at(32);
    if digest(id, ext, payload) != hash {
        return None;
    }
    let data: Data = serde_json::from_slice(payload).ok()?;
    let model = matches!(ext, "obj" | "glb" | "fbx" | "stl");
    let valid = match &data {
        Data::Image(t) => !model && image_ok(t),
        Data::Model(m) => {
            model
                && !m.tris.is_empty()
                && m.tris.len() <= MAX
                && m.size.iter().all(|v| v.is_finite() && *v > 0.)
                && m.tris
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|x| x.is_finite() && x.abs() <= 1e12)
                && m.embedded.as_ref().is_none_or(image_ok)
        }
    };
    valid.then_some(data)
}
pub fn store(root: &Path, id: &str, ext: &str, data: &Data) -> io::Result<()> {
    let size = match data {
        Data::Model(m) => m.tris.len() * 15 + m.embedded.as_ref().map_or(0, |t| t.rgb.len()),
        Data::Image(t) => t.rgb.len(),
    };
    if size > 1_400_000 {
        return Ok(());
    }
    let mut bytes = vec![0; 32];
    serde_json::to_writer(&mut bytes, data)?;
    if bytes.len() > LIMIT + 32 {
        return Ok(());
    }
    let hash = digest(id, ext, &bytes[32..]);
    bytes[..32].copy_from_slice(&hash);
    atomic(&root.join(format!("{id}.{ext}.bin")), &bytes)
}
#[test]
fn cache_restart_corruption_and_recovery() {
    let root = std::env::temp_dir().join(format!(
        "ridge-derived-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let src = root.join("assets");
    let cache = root.join("cache");
    fs::create_dir_all(&src).unwrap();
    let mesh = src.join("old.obj");
    let good = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3";
    fs::write(&mesh, good).unwrap();
    let scan = || super::Library::cached(&src, || false, vec![], Some(&cache));
    let first = scan();
    assert_eq!(first.items.len(), 1);
    let id = &first.items[0].id;
    assert_eq!(scan().disk_hits, 1);
    fs::write(cache.join(format!("{id}.obj.bin")), b"partial").unwrap();
    let restored = scan();
    assert_eq!(restored.disk_hits, 0);
    assert_eq!(restored.ids, first.ids);
    fs::write(&mesh, "invalid").unwrap();
    let recovered = scan();
    assert_eq!(recovered.ids, first.ids);
    assert!(!recovered.errors.is_empty());
    assert_eq!(manifest(&cache)["old.obj"], *id);
    fs::write(&mesh, format!("{good}\n#changed")).unwrap();
    let updated = scan();
    assert_ne!(updated.ids, first.ids);
    assert_eq!(scan().disk_hits, 1);
    fs::remove_dir_all(root).unwrap();
}

// Store source bytes separately so recovered scenes can be packaged again.
pub fn backup(dir: &Path, id: &str, ext: &str, bytes: &[u8]) -> io::Result<()> {
    let path = dir.join("sources").join(format!("{id}.{ext}"));
    if super::read(&path).is_ok_and(|b| b == bytes) {
        return Ok(());
    }
    atomic(&path, bytes)
}
pub fn restore(
    root: &Path,
    dir: &Path,
    scene: &crate::Scene,
    lib: &super::Library,
) -> io::Result<(usize, usize)> {
    let ids: std::collections::BTreeSet<_> = scene
        .objects
        .iter()
        .flat_map(|o| [&o.asset, &o.texture, &o.surface.normal])
        .flatten()
        .collect();
    let mut count = 0;
    let mut missing = 0;
    fs::create_dir_all(root)?;
    for id in ids {
        if !crate::valid_asset(id) {
            missing += 1;
            continue;
        }
        if lib
            .ids
            .get(id)
            .and_then(|i| lib.items.get(*i))
            .is_some_and(|item| {
                super::read(&item.path).is_ok_and(|bytes| super::hash(&bytes) == *id)
            })
        {
            continue;
        }
        let mut found = false;
        for ext in [
            "obj", "stl", "fbx", "glb", "jpg", "jpeg", "png", "bmp", "tga",
        ] {
            let path = dir.join("sources").join(format!("{id}.{ext}"));
            let Ok(data) = super::read(&path) else {
                continue;
            };
            if super::hash(&data) != *id || super::parse(ext, &data).is_err() {
                continue;
            }
            let dst = root.join(format!("restored-{id}.{ext}"));
            if super::read(&dst).is_ok_and(|b| b == data) {
                found = true;
                break;
            }
            let mut f = fs::File::create_new(&dst)?;
            if let Err(e) = f.write_all(&data).and_then(|_| f.sync_all()) {
                drop(f);
                let _ = fs::remove_file(dst);
                return Err(e);
            }
            found = true;
            count += 1;
            break;
        }
        if !found {
            missing += 1;
        }
    }
    Ok((count, missing))
}
#[test]
fn recover_missing_sources_without_overwriting() {
    let dir = std::env::temp_dir().join(format!("ridge-recover-src-{}", std::process::id()));
    let root = dir.join("assets");
    fs::create_dir_all(&root).unwrap();
    let p = root.join("part.obj");
    let bytes = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3";
    fs::write(&p, bytes).unwrap();
    let lib = super::Library::cached(&root, || false, vec![], Some(&dir));
    let mut scene = crate::Scene::default();
    let id = super::hash(bytes);
    scene.objects[0].asset = Some(id.clone());
    scene.objects[1].asset = Some(id.clone());
    fs::remove_file(&p).unwrap();
    let run = || restore(&root, &dir, &scene, &lib);
    assert_eq!(run().unwrap(), (1, 0));
    assert_eq!(run().unwrap(), (0, 0));
    let dst = root.join(format!("restored-{id}.obj"));
    assert_eq!(fs::read(&dst).unwrap(), bytes);
    fs::write(&dst, "user file").unwrap();
    assert!(run().is_err());
    assert_eq!(fs::read(&dst).unwrap(), b"user file");
    fs::write(dir.join("sources").join(format!("{id}.obj")), "bad").unwrap();
    assert_eq!(run().unwrap(), (0, 1));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn source_larger_than_decoded_cache_budget() {
    let dir = std::env::temp_dir().join(format!("ridge-big-src-{}", std::process::id()));
    let root = dir.join("assets");
    fs::create_dir_all(&root).unwrap();
    let p = root.join("large.tga");
    let mut bytes = vec![0; 18 + 1536 * 1024 * 3];
    bytes[2] = 2;
    bytes[13] = 6;
    bytes[15] = 4;
    bytes[16] = 24;
    fs::write(&p, &bytes).unwrap();
    let lib = super::Library::cached(&root, || false, vec![], Some(&dir));
    assert!(lib.errors.is_empty(), "{:?}", lib.errors);
    let mut scene = crate::Scene::default();
    let id = super::hash(&bytes);
    scene.objects[0].texture = Some(id.clone());
    assert!(!dir.join(format!("{id}.tga.bin")).exists());
    fs::remove_file(p).unwrap();
    assert_eq!(restore(&root, &dir, &scene, &lib).unwrap(), (1, 0));
    assert_eq!(
        fs::read(root.join(format!("restored-{id}.tga"))).unwrap(),
        bytes
    );
    fs::remove_dir_all(dir).unwrap();
}
