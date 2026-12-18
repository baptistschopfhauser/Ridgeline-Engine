use super::*;
const CONFIG: &str = "project-data/.studio/layout.json";
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Layout {
    #[serde(default = "default_keys")]
    pub keys: [u8; 4],
    #[serde(default)]
    pub local_axes: bool,
    #[serde(default)]
    pub favorites: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub sensitivity: u8,
    #[serde(default)]
    pub orbit: bool,
    #[serde(default)]
    pub smooth: bool,
    #[serde(default)]
    pub collide: bool,
    #[serde(default = "default_inspector")]
    pub inspector: i32,
    #[serde(default)]
    pub dock: u8,
    #[serde(default)]
    pub detached: bool,
    #[serde(default)]
    pub bounds: Option<[i32; 4]>,
    #[serde(skip)]
    pub right_drag: bool,
    pub width: i32,
    pub height: i32,
    #[serde(skip)]
    pub window: (i32, i32),
    #[serde(skip)]
    pub active: Option<bool>,
}
fn default_keys() -> [u8; 4] {
    *b"QWER"
}
fn valid_keys(keys: [u8; 4]) -> bool {
    keys.iter()
        .enumerate()
        .all(|(i, k)| k.is_ascii_uppercase() && !b"FIJKLOU".contains(k) && !keys[..i].contains(k))
}
fn default_inspector() -> i32 {
    238
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            keys: default_keys(),
            local_axes: false,
            favorites: Default::default(),
            sensitivity: 0,
            orbit: false,
            smooth: false,
            collide: false,
            inspector: 238,
            dock: 0,
            detached: false,
            bounds: None,
            right_drag: false,
            width: 188,
            height: 193,
            window: (0, 0),
            active: None,
        }
    }
}
impl Layout {
    pub fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        let mut layout: Self = fs::read(CONFIG)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if !valid_keys(layout.keys) {
            layout.keys = default_keys()
        }
        layout
    }
    pub fn right(&self) -> i32 {
        self.inspector
            .clamp(238, (self.window.0 - self.size().0 - 494).clamp(238, 480))
    }
    pub fn persist(&self) {
        if cfg!(test) || launch::smoke() {
            return;
        }
        let result = fs::create_dir_all(Path::new(CONFIG).parent().unwrap())
            .and_then(|_| recovery::replace(CONFIG, &serde_json::to_vec(self)?));
        if let Err(e) = result {
            eprintln!("Layout save failed: {e}");
        }
    }
    pub fn size(&self) -> (i32, i32) {
        let (w, h) = self.window;
        (
            self.width.clamp(188, (w - 732).clamp(188, 480)),
            self.height.clamp(193, (h - 320).clamp(193, 660)),
        )
    }
}
impl Studio {
    pub fn begin_resize(&mut self, x: i32, y: i32) -> bool {
        if self.immersive || self.runtime.is_some() || self.inspect.is_some() {
            return false;
        }
        let (w, h) = self.layout.window;
        let (left, height) = self.layout.size();
        let bottom = h - if self.browser { height } else { 30 };
        if y >= 94 && y < h - 30 && (x - (w - self.layout.right())).abs() <= 3 {
            self.layout.right_drag = true;
            return true;
        }
        if self.browser && x < w - self.layout.right() && (y - bottom).abs() <= 3 {
            self.layout.active = Some(false);
        } else if y >= 94 && y < bottom && (x - left).abs() <= 3 {
            self.layout.active = Some(true);
        }
        self.layout.active.is_some()
    }
    pub fn end_resize(&mut self) {
        let right = std::mem::take(&mut self.layout.right_drag);
        if self.layout.active.take().is_some() || right {
            self.layout.persist();
        }
    }
}
#[test]
fn layout_resize_and_restore() {
    let mut a = Studio::new(Scene::default());
    a.layout.window = (1400, 900);
    assert!(a.begin_resize(188, 150));
    a.motion(330, 150, false);
    a.end_resize();
    assert_eq!(a.layout.size(), (330, 193));
    assert!(a.begin_resize(400, 707));
    a.motion(400, 500, false);
    a.end_resize();
    let mut b: Layout = serde_json::from_slice(&serde_json::to_vec(&a.layout).unwrap()).unwrap();
    b.window = (1400, 900);
    assert_eq!(b.size(), (330, 400));
    b.window = (920, 580);
    assert_eq!(b.size(), (188, 260));
    a.act(Action::Immersive);
    assert!(!a.begin_resize(330, 150));
}

impl Studio {
    pub fn commands(&self) -> Vec<(String, Action)> {
        use Action::*;
        let needle = self.text.trim().to_lowercase();
        if needle == "object actions"
            && let Some(o) = self.scene.objects.get(self.sel)
        {
            return [
                ("Focus", Focus),
                ("Duplicate", Duplicate),
                (if o.surface.locked { "Unlock" } else { "Lock" }, LockObject),
                (if o.surface.hidden { "Show" } else { "Hide" }, HideObject),
                ("Isolate", Isolate),
                ("Show all", ShowAll),
                ("Snap to mesh below", MeshSnap),
                ("Mark selection", Mark),
            ]
            .into_iter()
            .map(|(label, a)| (format!("{label}    /    {}", o.name), a))
            .collect();
        }
        let names = ["Move", "Scale", "Rotate", "Reset"];
        let labels: [String; 4] =
            std::array::from_fn(|i| format!("{}   {}", names[i], self.layout.keys[i] as char));
        let mut entries: Vec<_> = [
            ("Scene A   Main", SceneTab(false)),
            ("Scene B   Alternate", SceneTab(true)),
            #[cfg(windows)]
            ("Float console and timeline", Detach),
            ("Console   Session log", Dock(1)),
            ("Timeline   Edit history", Dock(2)),
            ("Save active scene   Ctrl + S", Save),
            ("Play from spawn   F5", Play),
            ("Play here   Shift + F5", PlayHere),
            ("Second viewport   Top inset", Inset),
            ("Full viewport   F11", Immersive),
            ("Focus selection   F", Focus),
            (labels[0].as_str(), Choose(Tool::Move)),
            (labels[1].as_str(), Choose(Tool::Scale)),
            (labels[2].as_str(), Choose(Tool::Rotate)),
            (labels[3].as_str(), ResetTool),
            ("Bind QWER   Restore tool keys", Bind(*b"QWER")),
            ("Bind WREX   Move Scale Rotate Reset", Bind(*b"WREX")),
            ("Add cube", Add),
            ("Duplicate selection", Duplicate),
            ("Reset view", Home),
            ("Clear normal map", Normal(None)),
            ("Material environment refraction toggle", Transmission),
            ("Material thin scattering toggle", Scatter),
            ("Material area quality cycle", AreaQuality),
            ("Material metrics", MaterialMetrics),
            ("Material clear coat toggle", Coat),
            ("Material anisotropy toggle", Anisotropic),
            ("Node canvas", Board),
            ("Material graph", Dock(3)),
            ("Camera path   Play saved views", CameraPath),
            ("Local axes toggle   Move", LocalAxes),
            ("Camera collision toggle", CameraCollision),
            ("Camera cinematic acceleration", Smooth),
            #[cfg(windows)]
            ("Reload D3D11 tile shader", ReloadTiles),
            ("Planet   Earth scale flight", Planet),
            ("Light gallery   GI showcase", Gallery),
            ("Lighting panel", Dock(4)),
            ("GI live   Update probes", LiveGi),
            ("GI bake   Store probes", BakeGi),
            ("GI off   Remove probes", GiOff),
            ("Path trace   Save PNG", PathCapture),
            ("Hour default   Reset sun", Hour(None)),
            ("Kelvin off   Use lamp tint", Kelvin(0)),
            ("Sun shadows   Toggle cascades", SunShadows),
            ("Edge AA   Anti-aliasing   Auto / Off / On", EdgeAA),
            ("View lit", Diagnostic(0)),
            ("View unlit", Diagnostic(1)),
            ("View normals", Diagnostic(2)),
            ("View wireframe", Diagnostic(3)),
            ("View shader cost estimate", Diagnostic(4)),
            ("Snap pivot to nearest vertex", VertexSnap),
            ("Snap to mesh below", MeshSnap),
            ("Collision debug view", CollisionView),
            ("Drop bounce off", Rebound(0)),
            ("Drop bounce soft", Rebound(30)),
            ("Drop bounce high", Rebound(75)),
            ("Snap to surface below", GroundSnap),
            ("Camera sensitivity cycle", Sensitivity),
            ("Orbit selection toggle", Orbit),
            ("Front view", AxisView(0)),
            ("Back view", AxisView(1)),
            ("Top view", AxisView(2)),
            ("Bottom view", AxisView(3)),
            ("Left view", AxisView(4)),
            ("Right view", AxisView(5)),
            ("Show favorite assets", Filter(3)),
            ("Lock or unlock object", LockObject),
            ("Hide or reveal object", HideObject),
            ("Isolate selected objects", Isolate),
            ("Show all objects", ShowAll),
            ("Mark object for group edit", Mark),
            ("Clear marked objects", ClearMarks),
            ("Remove from collection", Uncollect),
            ("Align marked objects on X", Align(0)),
            ("Align marked objects on Y", Align(1)),
            ("Align marked objects on Z", Align(2)),
            ("Parent marked objects to active", AttachMarked),
            ("Select parent in Outliner", JumpParent),
            ("Detach active from parent", DetachParent),
            ("Move hierarchy +X", Family(1)),
            ("Move hierarchy -X", Family(-1)),
            ("Reset panel sizes", ResetPanels),
            ("Toggle projection", Perspective),
            ("Performance stats", Stats),
            ("Content browser", ToggleBrowser),
            ("Levels", Levels),
            ("Physics playground", Playground),
            ("Neon Courier   Third person", Courier),
            ("Meridian Bay   Open world race", Bay),
            ("Material Lab   PBR sphere grid", Lab),
            ("Refresh assets", Refresh),
            ("Restore missing scene assets", RestoreAssets),
            ("Cancel asset refresh", CancelLoad),
            ("Undo", Undo),
            ("Redo", Redo),
        ]
        .into_iter()
        .filter(|(label, _)| label.to_lowercase().contains(&needle))
        .map(|(label, a)| (label.to_string(), a))
        .collect();
        if let Some(h) = needle
            .strip_prefix("hour ")
            .and_then(|s| s.parse::<u8>().ok())
            .filter(|h| *h < 24)
        {
            entries.insert(0, (format!("Set hour   {h:02}:00"), Hour(Some(h))));
        }
        if let Some(k) = needle
            .strip_prefix("kelvin ")
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|k| (1000..=20000).contains(k))
        {
            entries.insert(0, (format!("Lamp temperature   {k} K"), Kelvin(k)));
        }
        if let Some(keys) = needle.strip_prefix("bind ")
            && let Ok(keys) = <[u8; 4]>::try_from(keys.to_ascii_uppercase().as_bytes())
        {
            entries.clear();
            if valid_keys(keys) {
                entries.push((
                    format!(
                        "Bind Move {} / Scale {} / Rotate {} / Reset {}",
                        keys[0] as char, keys[1] as char, keys[2] as char, keys[3] as char
                    ),
                    Bind(keys),
                ));
            }
        }
        if needle == "pivot" || needle.starts_with("pivot ") {
            entries.insert(
                0,
                (
                    if needle == "pivot" {
                        "Pivot reset / type pivot X Y Z".to_string()
                    } else {
                        format!("Set {needle}")
                    },
                    Pivot,
                ),
            );
        }
        if let Some(label) = needle.strip_prefix("collect ")
            && !label.trim().is_empty()
        {
            entries.insert(
                0,
                (format!("Assign collection / {}", label.trim()), Collect),
            );
        }
        let mut names = std::collections::BTreeSet::new();
        for (i, o) in self.scene.objects.iter().enumerate() {
            let name = &o.surface.collection;
            if !name.is_empty() && names.insert(name) {
                let title = format!("Collection   {name}");
                if title.to_lowercase().contains(&needle) {
                    entries.push((title, RecallCollection(i)));
                }
            }
        }
        for i in 0..8 {
            for (label, action) in [
                ("Drop collision group", CollisionGroup(i)),
                ("Assign layer", SetLayer(i)),
                ("Select layer", RecallLayer(i)),
                ("Toggle layer", ToggleLayer(i)),
                ("Save group", SaveGroup(i)),
                ("Recall group", RecallGroup(i)),
            ] {
                let name = format!("{label} {}", i + 1);
                if name.to_lowercase().contains(&needle) {
                    entries.push((name, action));
                }
            }
        }
        if !needle.is_empty() {
            entries.extend(
                self.scene
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.name.to_lowercase().contains(&needle))
                    .take(8)
                    .map(|(i, o)| (format!("Object   {}   #{}", o.name, o.id), Select(i))),
            );
        }
        if !needle.is_empty() {
            entries.extend(
                self.lib
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| it.name.to_lowercase().contains(&needle))
                    .take(8)
                    .map(|(i, it)| (format!("Asset   {}", it.name), InspectAsset(i))),
            );
        }
        entries.truncate(8);
        entries
    }
    pub fn open_commands(&mut self) {
        if self.runtime.is_none()
            && !self.immersive
            && self.fly.anchor.is_none()
            && self.field.is_none()
        {
            self.act(Action::Field(Field::Command));
        }
    }
}
#[test]
fn command_input_isolated() {
    let mut a = Studio::new(Scene::default());
    let scene = a.scene.clone();
    a.open_commands();
    for c in "werkstatt".chars() {
        a.type_char(c);
    }
    assert!(matches!(a.commands()[0].1, Action::Select(0)));
    a.type_char('\r');
    assert_eq!(a.scene, scene);
    a.open_commands();
    for c in "full view".chars() {
        a.type_char(c);
    }
    a.type_char('\r');
    assert!(a.immersive);
}

pub const ALT: &str = "project-data/scene-b.json";
pub struct Document {
    scene: Scene,
    history: Vec<Scene>,
    redo: Vec<Scene>,
    sel: usize,
    dirty: bool,
    center: [f64; 3],
    angle: f64,
    zoom: f64,
    fly: flight::Flight,
    perspective: bool,
    scroll: usize,
    levels: levels::Levels,
    tool: Tool,
}
impl Studio {
    pub fn scene_path(&self) -> &'static str {
        if self.second { ALT } else { PATH }
    }
    pub fn other_dirty(&self) -> bool {
        self.other.as_ref().is_some_and(|d| d.dirty)
    }
    pub fn log_status(&mut self) {
        if self.messages.back() != Some(&self.status) {
            if self.messages.len() >= 128 {
                self.messages.pop_front();
            }
            if !self.messages.is_empty() {
                self.notice = Some(Instant::now());
            }
            self.messages.push_back(self.status.clone());
        }
    }
    pub fn switch_scene(&mut self, second: bool) {
        if self.second == second || self.runtime.is_some() || self.standalone {
            return;
        }
        self.marked.clear();
        if self.other.is_none() {
            let scene = if cfg!(test) {
                Scene::default()
            } else {
                match load(ALT) {
                    Ok(s) => s,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => Scene::default(),
                    Err(e) => {
                        self.status = format!("Cannot open Scene B: {e}");
                        return;
                    }
                }
            };
            self.other = Some(Box::new(Document {
                scene,
                history: vec![],
                redo: vec![],
                sel: 0,
                dirty: false,
                center: [0., 4., -16.],
                angle: 0.55,
                zoom: 13.,
                fly: Default::default(),
                perspective: true,
                scroll: 0,
                levels: Default::default(),
                tool: Tool::Move,
            }));
        }
        self.fly.anchor = None;
        let doc = self.other.as_mut().unwrap();
        macro_rules! exchange { ($($field:ident),*)=>{$(std::mem::swap(&mut self.$field,&mut doc.$field);)*};}
        exchange!(
            scene, history, redo, sel, dirty, center, angle, zoom, fly, scroll, levels, tool
        );
        std::mem::swap(&mut self.frame.perspective, &mut doc.perspective);
        self.second = second;
        self.catalog.resolve(&self.lib, &self.scene);
        self.buttons.clear();
        self.widget = Default::default();
        self.field = None;
        self.repaint = true;
        self.status = format!("Active   /   {}", self.scene_path());
    }
}
#[test]
fn separate_documents() {
    let mut a = Studio::new(Scene::default());
    a.act(Action::Add);
    let first = a.scene.clone();
    let selected = a.sel;
    a.zoom = 27.;
    a.act(Action::SceneTab(true));
    assert!(a.other_dirty());
    assert_eq!(a.scene_path(), ALT);
    assert!(a.history.is_empty());
    a.act(Action::Blank);
    let b = a.scene.clone();
    a.act(Action::SceneTab(false));
    assert_eq!(a.scene, first);
    assert_eq!(a.sel, selected);
    assert_eq!(a.zoom, 27.);
    a.act(Action::Revision(0));
    assert_eq!(a.scene, Scene::default());
    a.act(Action::Revision(1));
    assert_eq!(a.scene, first);
    a.act(Action::SceneTab(true));
    assert_eq!(a.scene, b);
    a.act(Action::Play);
    a.act(Action::SceneTab(false));
    assert!(a.second);
}
impl Studio {
    pub fn navigate_command(&mut self, down: bool) {
        let n = self.commands().len().max(1);
        self.command_row = (self.command_row + if down { 1 } else { n - 1 }) % n;
    }
}

#[test]
fn legacy_layout_and_command_navigation() {
    let mut a = Studio::new(Scene::default());
    a.layout = serde_json::from_str(r#"{"width":220,"height":210}"#).unwrap();
    a.layout.window = (1400, 800);
    assert!(a.begin_resize(1162, 250));
    a.motion(1030, 250, false);
    a.end_resize();
    assert_eq!(a.layout.right(), 370);
    a.layout.window = (920, 580);
    assert_eq!(a.layout.right(), 238);
    a.open_commands();
    a.navigate_command(true);
    a.type_char('\r');
    assert!(a.second);
    a.open_commands();
    a.navigate_command(false);
    a.type_char('a');
    assert_eq!(a.command_row, 0);
}
#[test]
fn asset_command_opens_preview() {
    let root = Path::new("target/search-test/assets");
    starter::seed(root).unwrap();
    let mut a = Studio::new(Scene::default());
    a.lib = Library::scan(root);
    a.open_commands();
    for c in "cabin.obj".chars() {
        a.type_char(c);
    }
    a.type_char('\r');
    assert!(a.inspect.is_some());
}

#[test]
fn remap_transform_keys() {
    let mut a = Studio::new(Scene::default());
    a.text = "bind wrex".into();
    let action = a.commands()[0].1;
    a.act(action);
    assert!(a.shortcut(82, false));
    assert!(a.tool == Tool::Scale);
    assert!(a.shortcut(87, false));
    assert!(a.tool == Tool::Move);
    let saved = serde_json::to_string(&a.layout).unwrap();
    assert_eq!(
        serde_json::from_str::<Layout>(&saved).unwrap().keys,
        *b"WREX"
    );
    for bad in ["bind wwww", "bind fghs", "bind 1234"] {
        a.text = bad.into();
        assert!(a.commands().is_empty());
    }
}

#[test]
fn parenting_undo_protection_and_cycles() {
    let mut a = Studio::new(Scene::default());
    a.sel = 0;
    let [root, child] = [a.scene.objects[0].id, a.scene.objects[1].id];
    a.marked.insert(child);
    a.act(Action::AttachMarked);
    assert_eq!(a.scene.objects[1].parent, Some(root));
    assert!(a.marked.is_empty());
    a.sel = 1;
    a.act(Action::JumpParent);
    assert_eq!(a.sel, 0);
    let linked = a.scene.clone();
    a.sel = 1;
    a.marked.clear();
    a.marked.insert(root);
    a.act(Action::AttachMarked);
    assert_eq!(a.scene, linked);
    a.marked.clear();
    a.sel = 0;
    a.act(Action::Edit(7, 1.));
    assert_ne!(a.scene.objects[1].position, linked.objects[1].position);
    a.act(Action::Undo);
    assert_eq!(a.scene, linked);
    a.scene.objects[1].surface.locked = true;
    let locked = a.scene.clone();
    a.act(Action::Edit(0, 1.));
    assert_eq!(a.scene, locked);
    a.scene.objects[1].surface.locked = false;
    a.sel = 1;
    a.act(Action::DetachParent);
    assert_eq!(a.scene.objects[1].parent, None);
}
