use super::*;
use std::collections::{BTreeMap, HashMap};
const INDEX: &str = "project-data/.studio/assets-v1.json";
/// The content hash remains authoritative. Paths are only hints for user-triggered relinking.
#[derive(Default)]
pub struct Catalog {
    names: BTreeMap<String, String>,
    pub replacements: HashMap<String, String>,
    pub missing: Vec<String>,
    pub error: usize,
    pub waiting: bool,
    check: Option<std::thread::JoinHandle<bool>>,
    last: Option<Instant>,
}
fn normalize(s: &str) -> String {
    s.replace('\\', "/")
}
impl Catalog {
    pub fn update(&mut self, lib: &Library) -> io::Result<()> {
        if !cfg!(test) && self.names.is_empty() && Path::new(INDEX).is_file() {
            let bytes = fs::read(INDEX)?;
            if bytes.len() > 8 * 1024 * 1024 {
                return Err(io::Error::other("Asset catalog too large"));
            }
            self.names = serde_json::from_slice(&bytes)?;
        }
        let mut changed = false;
        for item in &lib.items {
            let name = normalize(&item.name);
            if self.names.get(&item.id) != Some(&name) {
                changed = true;
                self.names.insert(item.id.clone(), name);
            }
        }
        if changed && !cfg!(test) {
            fs::create_dir_all("project-data/.studio")?;
            let temp = format!("{INDEX}.{}.tmp", std::process::id());
            fs::write(&temp, serde_json::to_vec(&self.names)?)?;
            fs::rename(temp, INDEX)?;
        }
        Ok(())
    }
    pub fn resolve(&mut self, lib: &Library, scene: &Scene) {
        self.replacements.clear();
        self.missing.clear();
        self.error = 0;
        for o in &scene.objects {
            for (id, model) in [(&o.asset, true), (&o.texture, false)] {
                if let Some(id) = id
                    && lib.get(id).is_none()
                {
                    let label = self.names.get(id);
                    let candidate = label.and_then(|name| {
                        lib.items.iter().find(|it| {
                            normalize(&it.name) == *name
                                && matches!(it.data, Data::Model(_)) == model
                        })
                    });
                    if let Some(item) = candidate {
                        self.replacements.insert(id.clone(), item.id.clone());
                    } else {
                        self.missing
                            .push(format!("{} / missing {}", o.name, label.unwrap_or(id)))
                    }
                }
            }
        }
    }
    pub fn relink(&self, scene: &mut Scene) {
        for o in &mut scene.objects {
            for id in [&mut o.asset, &mut o.texture].into_iter().flatten() {
                if let Some(new) = self.replacements.get(id) {
                    id.clone_from(new)
                }
            }
        }
    }
    pub fn changed(&mut self, signature: u64) -> bool {
        if self.check.as_ref().is_some_and(|job| job.is_finished()) {
            return self.check.take().unwrap().join().unwrap_or(false);
        }
        if self.check.is_none()
            && self
                .last
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs()
                >= 3
        {
            self.last = Some(Instant::now());
            self.check = Some(std::thread::spawn(move || {
                assets::signature(Path::new(assets::ROOT)) != signature
            }));
        }
        false
    }
}
#[test]
fn explicit_relink_after_source_change() {
    let p = std::env::temp_dir().join(format!(
        "openworld-relink-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&p).unwrap();
    let src = p.join("mesh.obj");
    fs::write(&src, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3").unwrap();
    let mut scene = Scene::default();
    let mut catalog = Catalog::default();
    let a = Library::scan(&p);
    catalog.update(&a).unwrap();
    scene.objects[0].asset = Some(a.items[0].id.clone());
    fs::write(&src, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n# updated").unwrap();
    let b = Library::scan(&p);
    assert_ne!(a.signature, b.signature);
    catalog.update(&b).unwrap();
    catalog.resolve(&b, &scene);
    assert_eq!(catalog.replacements.len(), 1);
    assert_eq!(scene.objects[0].asset.as_ref(), Some(&a.items[0].id));
    catalog.relink(&mut scene);
    assert_eq!(scene.objects[0].asset.as_ref(), Some(&b.items[0].id));
    fs::remove_dir_all(&p).unwrap()
}
