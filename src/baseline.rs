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
        for p in &it.preview {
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
