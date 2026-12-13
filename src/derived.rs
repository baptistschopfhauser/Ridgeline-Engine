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
fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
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
