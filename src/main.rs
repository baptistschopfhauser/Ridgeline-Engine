#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(test)]
use openworld_engine::Drive;
use openworld_engine::{
    Input, Object, Scene, assets, render,
    runtime::{Behavior, Runtime},
    starter,
};
use std::{fs, io, time::Instant};
#[cfg(test)]
mod baseline;
mod catalog;
mod flight;
mod input;
mod inspect;
mod launch;
mod levels;
mod light_jobs;
mod nodes;
mod package;
mod performance;
mod planet;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod platform;
mod recovery;
mod selection;
#[cfg(test)]
mod soak;
mod symbols;
mod ui;
mod viewport;
mod widget;
mod workspace;
use assets::{Data, Library};
use input::{Drag, Field, Tool};
use platform::{Canvas, Rect};
use std::path::Path;
use viewport::Renderer;
fn initial_scene() -> io::Result<Scene> {
    if cfg!(test) {
        return Ok(Scene::default());
    }
    load(PATH)
}
fn main() {
    if !cfg!(test) {
        let old = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            use std::io::Write;
            let dir = std::env::temp_dir().join("Ridgeline-crashes");
            if fs::create_dir_all(&dir).is_ok()
                && let Ok(mut log) =
                    fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(dir.join(format!(
                        "panic-{}-{}.log",
                        std::process::id(),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos()
                    )))
            {
                let _ = writeln!(
                    log,
                    "{} {info}\n{}",
                    env!("CARGO_PKG_VERSION"),
                    std::backtrace::Backtrace::force_capture()
                );
            }
            old(info);
        }));
        match launch::start() {
            Ok(true) => (),
            Ok(false) => return,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
    }
    platform::run()
}
impl Studio {
    fn click(&mut self, x: i32, y: i32) {
        if let Some(p) = &mut self.planet {
            if let Some(k) = p.hit(x, y) {
                self.view_key(k, false);
            }
            return;
        }
        if self.fly.anchor.is_some() {
            return;
        }
        self.drag = None;
        if self.field == Some(Field::Command) {
            self.field = None;
            if let Some(&(_, a)) = self
                .buttons
                .iter()
                .find(|(r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
            {
                self.act(a);
            }
            return;
        }
        self.field = None;
        if self.begin_resize(x, y) {
            return;
        }
        if let Some(&(_, a)) = self
            .buttons
            .iter()
            .find(|(r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
        {
            if matches!(a, Action::InsetPick) {
                if let Some(frame) = &self.inset
                    && let Some(index) = frame.pick(
                        (0, 0),
                        (x - self.left - 12) as usize,
                        (y - self.top - 38) as usize,
                    )
                {
                    self.act(Action::Select(index));
                }
                return;
            }
            self.act(a)
        } else if self.inspect.is_some() {
            self.inspect = None;
        } else if self.runtime.is_none() && x >= self.left && y >= self.top {
            if let Some(axis) = self.widget.hit(x, y) {
                self.begin_drag(x, y, Some(axis));
                return;
            }
            let x = (x - self.left) as usize;
            let y = (y - self.top) as usize;
            if let Some(index) = self.perf.pick(&self.frame, x, y) {
                self.act(Action::Select(index));
                self.begin_drag(x as i32 + self.left, y as i32 + self.top, None);
            }
        }
    }
    fn wheel(&mut self, x: i32, up: bool) {
        if let Some(p) = &mut self.planet {
            p.zoom(if up { -0.24 } else { 0.24 });
            return;
        }
        if self.board.open {
            self.board.zoom(up);
            return;
        }
        if self.runtime.is_some() {
            if let Some(r) = self.runtime.as_mut().and_then(|rt| rt.street_mut()) {
                r.zoom = (r.zoom * if up { 0.9 } else { 1.1 }).clamp(0.7, 1.8);
                return;
            }
            self.play_zoom = (self.play_zoom * if up { 1.15 } else { 1. / 1.15 }).clamp(8., 64.);
            self.repaint = true;
            return;
        }
        if self.inset.is_some()
            && self.buttons.iter().any(|(b, a)| {
                matches!(a, Action::InsetPick)
                    && (b.left..b.right).contains(&x)
                    && (b.top..b.bottom).contains(&self.pointer.1)
            })
        {
            let next = (self.inset_zoom * if up { 1.2 } else { 1. / 1.2 }).clamp(0.1, 100.);
            let difference = 1. / self.inset_zoom - 1. / next;
            self.inset_center[0] += (x - self.left - 128) as f64 * difference;
            self.inset_center[2] += (self.pointer.1 - self.top - 110) as f64 * difference;
            self.inset_zoom = next;
            self.repaint = true;
            return;
        }
        if self.fly.anchor.is_some() {
            self.fly.speed = (self.fly.speed * if up { 1.25 } else { 0.8 }).clamp(0.5, 256.);
            return;
        }
        if self.inspect.is_some() {
            self.change_preview(0., if up { 1.15 } else { 1. / 1.15 });
            return;
        }
        if x < self.left {
            self.scroll = self.scroll.saturating_add_signed(if up { -1 } else { 1 })
        } else {
            self.repaint = true;
            self.zoom = (self.zoom * if up { 1.15 } else { 1. / 1.15 }).clamp(2., 100.)
        }
    }
}
const PATH: &str = "project-data/scene.json";
fn load(path: &str) -> io::Result<Scene> {
    let s: Scene = serde_json::from_slice(&fs::read(path)?)?;
    s.validate()?;
    Ok(s)
}
fn save(s: &Scene, path: &str) -> io::Result<()> {
    s.validate()?;
    fs::create_dir_all(std::path::Path::new(path).parent().unwrap())?;
    recovery::replace(path, &serde_json::to_vec_pretty(s)?)
}
#[derive(Clone, Copy)]
enum Action {
    Choose(Tool),

    ResetTool,
    Add,
    Delete,
    Save,
    Undo,
    Play,
    PlayHere,
    Select(usize),
    Edit(usize, f64),
    Focus,
    Redo,
    Duplicate,
    ClearTexture,
    MaterialTab(bool),
    GameTab,
    SetBehavior(Behavior),
    FreeCamera,
    SetSpawn,
    ResetSpawn,
    Pause,
    Restart,
    Advance,
    ToggleCollision,
    ResetMaterial,
    LightingPage,
    Lab,
    Playground,
    Courier,
    Bay,
    AxisView(u8),
    Orbit,
    CameraCollision,
    Smooth,
    #[cfg(windows)]
    ReloadTiles,
    SunShadows,
    EdgeAA,
    Gallery,
    Planet,
    ClearObjects,
    BakeGi,
    LiveGi,
    GiOff,
    PathCapture,
    Hour(Option<u8>),
    Kelvin(u16),
    VertexSnap,
    MeshSnap,
    Diagnostic(u8),
    CollisionView,
    Inset,
    InsetPick,
    Rebound(u8),
    CollisionGroup(u8),
    Bind([u8; 4]),
    CameraPath,
    LocalAxes,
    Pivot,
    GroundSnap,
    Sensitivity,
    Favorite(usize),
    LockObject,
    HideObject,
    Isolate,
    ShowAll,
    Mark,
    ClearMarks,
    Collect,
    Uncollect,
    RecallCollection(usize),
    SetLayer(u8),
    RecallLayer(u8),
    ToggleLayer(u8),
    SaveGroup(u8),
    RecallGroup(u8),
    Align(usize),
    JumpParent,
    AttachMarked,
    DetachParent,
    Family(i8),
    GraphEdit(u8),
    Board,
    Wire(u8, usize, usize),
    GraphZoom,
    GraphExport,
    Normal(Option<usize>),
    Coat,
    Anisotropic,
    Transmission,
    Scatter,
    AreaQuality,
    MaterialMetrics,
    FinishToggle,
    CycleLamp,
    Sphere,
    Address,
    Alpha,
    Road,
    Perspective,
    RestoreAssets,
    Refresh,
    CancelLoad,
    Relink,
    Issue,
    Use(usize),
    Replace(usize),
    ClosePreview,
    Turn(f32),
    Usage(usize),
    ShowFolder(usize),
    Filter(u8),
    Page(isize),
    #[cfg(windows)]
    Import,
    Folder,
    Build,
    Stats,
    Scale,
    FrameLimit,
    RendererSwitch,
    Immersive,
    ResetPanels,
    SceneTab(bool),
    InspectAsset(usize),
    Dock(u8),
    #[cfg(windows)]
    Detach,
    Revision(usize),
    Expand,
    Home,
    ToggleBrowser,
    Step,
    Levels,
    Demo,
    District,
    Blank,
    Load(usize),
    NextLevel(isize),
    Field(Field),
    ApplyText(Field),
}
struct Studio {
    levels: levels::Levels,
    #[cfg(windows)]
    request_import: bool,
    inspect: Option<inspect::Inspect>,
    field: Option<Field>,
    text: String,
    query: String,
    object_filter: String,
    notice: Option<Instant>,
    pointer: (i32, i32),
    widget: widget::Widget,
    tool: Tool,
    drag: Option<Drag>,
    scene: Scene,
    board: nodes::Board,
    region: Option<selection::Region>,
    marked: std::collections::BTreeSet<u32>,
    sel: usize,
    history: Vec<Scene>,
    runtime: Option<Runtime>,
    play_spawn: [f64; 3],
    play_zoom: f64,
    editor_perspective: bool,
    center: [f64; 3],
    angle: f64,
    fly: flight::Flight,
    zoom: f64,
    buttons: Vec<(Rect, Action)>,
    status: String,
    last: Instant,
    acc: f64,
    scroll: usize,
    lib: Library,
    catalog: catalog::Catalog,
    inset_center: [f64; 3],
    inset_zoom: f64,
    inset: Option<Box<render::Frame>>,
    frame: render::Frame,
    repaint: bool,
    dirty: bool,
    redo: Vec<Scene>,
    filter: u8,
    page: usize,
    left: i32,
    top: i32,
    stats: bool,
    limit: u32,
    perf: performance::Performance,
    browser: bool,
    step: f64,
    fps: f32,
    count: u32,
    since: Instant,
    ms: f32,
    render_ms: f32,
    immersive: bool,
    layout: workspace::Layout,
    other: Option<Box<workspace::Document>>,
    second: bool,
    graph_zoom: bool,
    command_row: usize,
    messages: std::collections::VecDeque<String>,
    standalone: bool,
    lighting_page: bool,
    material: bool,
    game_tab: bool,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    planet: Option<planet::Explorer>,
    light_job: Option<light_jobs::Job>,
    loading: Option<std::thread::JoinHandle<Library>>,
}
impl Studio {
    fn new(scene: Scene) -> Self {
        let standalone = !cfg!(test) && Path::new("player.mode").is_file();
        let mut app = Self {
            levels: Default::default(),
            #[cfg(windows)]
            request_import: false,
            inspect: None,
            field: None,
            text: String::new(),
            query: String::new(),
            object_filter: String::new(),
            notice: None,
            pointer: (-1, -1),
            widget: Default::default(),
            tool: Tool::Move,
            drag: None,
            lib: Library::default(),
            catalog: Default::default(),
            inset_center: [0.; 3],
            inset_zoom: 1.,
            inset: None,
            frame: render::Frame::editor(),
            repaint: true,
            dirty: false,
            redo: vec![],
            filter: 0,
            page: 0,
            left: 0,
            top: 0,
            stats: false,
            limit: 0,
            perf: Default::default(),
            browser: true,
            step: 0.5,
            fps: 0.,
            count: 0,
            since: Instant::now(),
            ms: 0.,
            render_ms: 0.,
            immersive: false,
            layout: workspace::Layout::load(),
            other: None,
            second: false,
            graph_zoom: false,
            command_row: 0,
            messages: Default::default(),
            standalone,
            lighting_page: false,
            material: false,
            game_tab: false,
            cancel: Default::default(),
            planet: None,
            light_job: None,
            loading: None,
            scene,
            board: Default::default(),
            region: None,
            marked: Default::default(),
            sel: 0,
            history: vec![],
            runtime: None,
            play_spawn: [0.; 3],
            play_zoom: 24.,
            editor_perspective: true,
            center: [0., 4., -16.],
            angle: 0.55,
            fly: flight::Flight::default(),
            zoom: 13.,
            buttons: vec![],
            status: "Bereit".into(),
            last: Instant::now(),
            acc: 0.,
            scroll: 0,
        };
        if let Some([pitch, distance]) = app.scene.game.lens {
            let [x, z, yaw] = app.scene.game.spawn;
            app.center = [x, 2., z];
            app.angle = yaw.to_radians();
            app.fly.pitch = pitch;
            app.zoom = 640. / distance;
        }
        if !cfg!(test) {
            if (std::env::args_os().any(|a| a == "--gpu")
                || (cfg!(windows)
                    && !standalone
                    && fs::read_to_string("project-data/.studio/renderer.txt")
                        .is_ok_and(|s| s.trim() == "d3d11")))
                && !std::env::args_os().any(|a| a == "--cpu")
            {
                app.frame.set_gpu(true);
            }
            if !cfg!(windows) {
                app.layout.detached = false;
            }
            if app.layout.detached {
                app.browser = false;
            }
            if standalone {
                app.lib = Library::scan(Path::new(assets::ROOT));
                app.play_spawn = app.scene.game.spawn;
                app.runtime = Some(Runtime::new(&app.scene));
                app.frame.perspective = true;
                app.perf.adaptive();
                app.stats = false
            } else {
                app.catalog.waiting = !Path::new(PATH).exists();
                app.refresh()
            }
        }
        app
    }
    fn refresh(&mut self) {
        if self.loading.is_none() {
            self.status = "Loading assets...".into();
            self.cancel = Default::default();
            let previous = self.lib.items.clone();
            let cancel = self.cancel.clone();
            self.loading = Some(std::thread::spawn(move || {
                let root = Path::new(assets::ROOT);
                if let Err(e) = fs::create_dir_all(root) {
                    return Library {
                        errors: vec![e.to_string()],
                        ..Default::default()
                    };
                }
                let starter = starter::seed(root);
                let mut lib = Library::cached(
                    root,
                    || cancel.load(std::sync::atomic::Ordering::Relaxed),
                    previous,
                    Some(Path::new("project-data/.studio/derived-v1")),
                );
                if let Err(e) = starter {
                    lib.errors.push(e.to_string())
                }
                lib
            }));
        }
    }
    fn poll(&mut self) {
        self.poll_lighting();
        if !cfg!(test)
            && !self.standalone
            && self.runtime.is_none()
            && self.loading.is_none()
            && self.catalog.changed(self.lib.signature)
        {
            self.refresh()
        }
        if !cfg!(test)
            && !self.standalone
            && self.runtime.is_none()
            && self.dirty
            && self.levels.pending
            && self
                .levels
                .last
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs()
                >= 60
        {
            self.levels.last = Some(Instant::now());
            if let Err(e) = self.levels.autosave(&self.scene) {
                self.status = format!("Autosave: {e}")
            }
        }
        if self.loading.as_ref().is_some_and(|job| job.is_finished()) {
            match self.loading.take().unwrap().join() {
                Ok(_) if self.cancel.load(std::sync::atomic::Ordering::Relaxed) => {
                    self.status = "Asset refresh cancelled".into();
                    self.lib.signature = assets::signature(Path::new(assets::ROOT));
                }
                Ok(lib) if !lib.errors.is_empty() && !self.lib.items.is_empty() => {
                    self.lib.signature = lib.signature;
                    self.lib.errors = lib.errors;
                    self.status = format!(
                        "Refresh rejected, keeping previous assets / {}",
                        self.lib.errors[0]
                    );
                }
                Ok(lib) => {
                    self.inspect = None;
                    self.lib = lib;
                    if std::mem::take(&mut self.catalog.waiting)
                        && !self.second
                        && self.runtime.is_none()
                        && !self.dirty
                        && self.scene == Scene::default()
                        && self.lib.items.len() >= 6
                    {
                        self.scene = levels::demo(&self.lib);
                    }
                    if let Err(e) = self.catalog.update(&self.lib) {
                        self.lib.errors.push(format!("Catalog: {e}"))
                    }
                    self.catalog.resolve(&self.lib, &self.scene);
                    self.page = 0;
                    self.repaint = true;
                    self.status = if let Some(e) = self.lib.errors.first() {
                        format!("{} errors | {}", self.lib.errors.len(), e)
                    } else {
                        format!(
                            "{} assets / {} memory / {} disk",
                            self.lib.items.len(),
                            self.lib.reused,
                            self.lib.disk_hits
                        )
                    };
                }
                Err(_) => self.status = "Import failed".into(),
            }
        }
    }
    fn act(&mut self, a: Action) {
        if self.planet.is_some() {
            return;
        }
        self.apply(a);
        self.log_status();
        if matches!(
            a,
            Action::Relink
                | Action::Load(_)
                | Action::Undo
                | Action::Redo
                | Action::Demo
                | Action::District
                | Action::Blank
                | Action::Delete
                | Action::Replace(_)
                | Action::Use(_)
                | Action::Normal(_)
                | Action::ClearTexture
                | Action::ResetMaterial
        ) {
            self.catalog.resolve(&self.lib, &self.scene)
        }
    }
    fn apply(&mut self, a: Action) {
        self.region = None;
        use Action::*;
        if matches!(
            a,
            Demo | District | Gallery | Bay | Lab | Load(_) | SceneTab(_) | Blank
        ) {
            self.object_filter.clear();
        }
        if self.board.open && !matches!(a, Board | Undo | Redo | Wire(..) | GraphExport) {
            return;
        }
        if matches!(a, Board) {
            if self.runtime.is_none()
                && self
                    .scene
                    .objects
                    .get(self.sel)
                    .is_some_and(|o| o.surface.graph.is_some())
            {
                self.board.cancel();
                self.board.open = !self.board.open;
                self.repaint = true;
                self.status = "Material graph".into();
            } else {
                self.status = "Select a graph preset first".into();
            }
            return;
        }
        self.drag = None;
        self.repaint = true;
        if let Turn(t) = a {
            self.change_preview(t, 1.);
            return;
        }
        self.inspect = None;
        if let Some(runtime) = self.runtime.as_mut() {
            match a {
                Pause => {
                    runtime.toggle_pause();
                    self.acc = 0.;
                    self.last = Instant::now();
                    return;
                }
                Advance if runtime.paused => {
                    runtime.step(
                        &Input {
                            throttle: 0.,
                            steering: 0.,
                        },
                        0.,
                    );
                    return;
                }
                Restart => {
                    *runtime = Runtime::at(&self.scene, self.play_spawn);
                    self.acc = 0.;
                    return;
                }
                _ => (),
            }
        }
        if matches!(a, RendererSwitch) {
            self.frame.set_gpu(!self.frame.gpu_active());
            if !self.standalone && !cfg!(test) {
                let dir = Path::new("project-data/.studio");
                if let Err(e) = fs::create_dir_all(dir).and_then(|_| {
                    fs::write(
                        dir.join("renderer.txt"),
                        if self.frame.gpu_active() {
                            "d3d11"
                        } else {
                            "cpu"
                        },
                    )
                }) {
                    self.status = format!("Cannot save renderer preference: {e}");
                    return;
                }
            }
            self.perf.samples.clear();
            self.status = self.frame.backend_error.clone().unwrap_or_else(|| {
                if self.frame.gpu_active() {
                    "Direct3D 11 compute active".into()
                } else {
                    "CPU renderer active".into()
                }
            });
            return;
        }
        if self.standalone {
            return;
        }
        if matches!(a, Perspective) {
            self.frame.perspective = !self.frame.perspective;
            return;
        }
        if matches!(a, ResetPanels) && self.runtime.is_none() {
            self.layout.detached = false;
            self.layout.bounds = None;
            self.layout.inspector = 238;
            self.layout.dock = 0;
            self.browser = true;
            self.levels.show = false;
            self.layout.width = 188;
            self.layout.height = 193;
            self.layout.active = Some(false);
            self.end_resize();
            return;
        }
        if matches!(a, Immersive) && self.runtime.is_none() {
            self.immersive = !self.immersive;
            return;
        }
        if matches!(a, FrameLimit) {
            self.limit = match self.limit {
                0 => 144,
                144 => 120,
                120 => 60,
                _ => 0,
            };
            return;
        }
        if matches!(a, EdgeAA) {
            self.frame.edge_aa = match self.frame.edge_aa {
                None => Some(false),
                Some(false) => Some(true),
                Some(true) => None,
            };
            self.status = match self.frame.edge_aa {
                None => "Edge AA   /   Auto for GI scenes",
                Some(true) => "Edge AA   /   On",
                Some(false) => "Edge AA   /   Off",
            }
            .into();
            return;
        }
        if matches!(a, Scale) {
            self.perf.cycle();
            return;
        }
        if matches!(a, Expand) {
            self.perf.expanded = !self.perf.expanded;
            return;
        }
        if matches!(a, Stats) {
            self.stats = !self.stats;
            return;
        }
        if matches!(a, Play | PlayHere) {
            self.fly.path = None;
            self.fly.anchor = None;
            self.field = None;
            self.runtime = if self.runtime.is_some() {
                self.frame.perspective = self.editor_perspective;
                None
            } else {
                self.editor_perspective = self.frame.perspective;
                self.frame.perspective = true;
                self.play_spawn = if matches!(a, PlayHere) {
                    self.camera_spawn()
                } else {
                    self.scene.game.spawn
                };
                Some(Runtime::at(&self.scene, self.play_spawn))
            };
            self.last = Instant::now();
            self.acc = 0.;
            return;
        }
        if self.runtime.is_some() {
            return;
        }
        match a {
            Planet => {
                self.planet = Some(planet::Explorer::default());
                self.field = None;
                self.fly.anchor = None;
                self.fly.path = None;
                self.drag = None;
                self.buttons.clear();
                self.last = Instant::now();
                return;
            }
            SceneTab(second) => {
                self.switch_scene(second);
                return;
            }
            InspectAsset(i) => {
                self.inspect_asset(i);
                return;
            }
            #[cfg(windows)]
            Detach => {
                self.layout.detached = true;
                if self.layout.dock == 0 {
                    self.layout.dock = 1;
                }
                self.browser = false;
                self.levels.show = false;
                self.layout.persist();
                return;
            }
            Dock(mode) => {
                self.layout.detached = false;
                self.browser = true;
                self.levels.show = false;
                self.layout.dock = mode;
                self.layout.persist();
                return;
            }
            Revision(index) => {
                let current = self.history.len();
                if index <= current + self.redo.len() {
                    for _ in 0..current.abs_diff(index) {
                        self.act(if index < current { Undo } else { Redo });
                    }
                }
                return;
            }
            ClearObjects => {
                self.field = None;
                self.object_filter.clear();
                self.scroll = 0;
                return;
            }
            Field(f) => {
                self.command_row = 0;
                self.field = Some(f);
                self.text.clear();
                if f == input::Field::Wiring
                    && let Some(g) = self
                        .scene
                        .objects
                        .get(self.sel)
                        .and_then(|o| o.surface.graph.as_ref())
                {
                    self.text = g.wiring();
                }
                if f == input::Field::Objects {
                    self.text.clone_from(&self.object_filter);
                }
                if f == input::Field::Find {
                    self.query.clear();
                    self.page = 0
                }
                return;
            }
            ClosePreview => return,
            Usage(i) => {
                self.focus_usage(i);
                return;
            }
            ShowFolder(i) => {
                if let Some(it) = self.lib.items.get(i) {
                    self.query = Path::new(&it.name)
                        .parent()
                        .filter(|p| !p.as_os_str().is_empty())
                        .map(|p| format!("{}{}", p.display(), std::path::MAIN_SEPARATOR))
                        .unwrap_or_default();
                    self.filter = 0;
                    self.page = 0;
                }
                return;
            }
            Choose(tool) => {
                self.tool = tool;
                self.game_tab = false;
                self.material = false;
                self.status = tool.hint().into();
                return;
            }
            GameTab => {
                self.game_tab = true;
                return;
            }
            AxisView(mode) => {
                use std::f64::consts::{FRAC_PI_2, PI};
                (self.angle, self.fly.pitch) = match mode {
                    1 => (PI, 0.),
                    2 => (0., FRAC_PI_2),
                    3 => (0., -FRAC_PI_2),
                    4 => (FRAC_PI_2, 0.),
                    5 => (-FRAC_PI_2, 0.),
                    _ => (0., 0.),
                };
                self.frame.perspective = false;
                return;
            }
            CameraCollision | Smooth => {
                let value = if matches!(a, Smooth) {
                    &mut self.layout.smooth
                } else {
                    &mut self.layout.collide
                };
                *value = !*value;
                self.status = format!(
                    "Camera collision {} / smooth {}",
                    self.layout.collide, self.layout.smooth
                );
                self.layout.persist();
                return;
            }
            Inset => {
                self.inset = if self.inset.is_some() {
                    None
                } else {
                    self.inset_center = self.center;
                    self.inset_zoom = (self.zoom * 0.2).clamp(0.5, 12.);
                    Some(Box::new(render::Frame::editor()))
                };
                return;
            }
            #[cfg(windows)]
            ReloadTiles => {
                use std::io::Read;
                let result = (|| -> Result<(), String> {
                    let mut src = Vec::new();
                    if let Some(path) = std::env::var_os("RIDGELINE_TILE_SHADER") {
                        if !Path::new(&path).is_absolute() {
                            return Err("Use an absolute RIDGELINE_TILE_SHADER path".into());
                        }
                        fs::File::open(path)
                            .and_then(|f| f.take(262145).read_to_end(&mut src))
                            .map_err(|e| e.to_string())?;
                    } else {
                        src.extend_from_slice(include_bytes!("tiles.hlsl"));
                    }
                    self.frame.reload_tiles(&src)
                })();
                self.status = match result {
                    Ok(()) => "D3D11 tile shader reloaded".into(),
                    Err(e) => format!(
                        "Reload rejected / {}",
                        e.lines()
                            .next()
                            .unwrap_or("Compile error")
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(140)
                            .collect::<String>()
                    ),
                };
                return;
            }
            Diagnostic(i) => {
                self.frame.collision_view = false;
                self.frame.diagnostic = i;
                self.status = [
                    "Lit",
                    "Unlit",
                    "Face normals",
                    "Wireframe / CPU",
                    "Estimated material cost / green to red",
                ][i as usize]
                    .into();
                return;
            }
            CollisionView => {
                self.frame.diagnostic = 0;
                self.frame.collision_view = !self.frame.collision_view;
                self.status = format!("Collision view {}", self.frame.collision_view);
                return;
            }
            Bind(keys) => {
                self.layout.keys = keys;
                self.layout.persist();
                self.status = format!("Tool keys   {}", String::from_utf8_lossy(&keys));
                return;
            }
            CameraPath => {
                if self.runtime.is_none() {
                    self.fly.path = Some(0.);
                    self.path_step(0.);
                }
                return;
            }
            LocalAxes => {
                self.layout.local_axes = !self.layout.local_axes;
                self.layout.persist();
                self.status = if self.layout.local_axes {
                    "Move in local axes"
                } else {
                    "Move in world axes"
                }
                .into();
                return;
            }
            Orbit => {
                self.layout.orbit = !self.layout.orbit;
                if self.layout.orbit
                    && let Some(o) = self.scene.objects.get(self.sel)
                {
                    self.center = o.position;
                }
                self.status = format!("Orbit {}", self.layout.orbit);
                self.layout.persist();
                return;
            }
            Sensitivity => {
                self.layout.sensitivity = (self.layout.sensitivity % 4 + 1) % 4;
                self.layout.persist();
                self.status = format!(
                    "Look sensitivity {}%",
                    [100, 50, 150, 200][self.layout.sensitivity as usize]
                );
                return;
            }
            Favorite(i) => {
                if let Some(it) = self.lib.items.get(i) {
                    if !self.layout.favorites.remove(&it.id) {
                        self.layout.favorites.insert(it.id.clone());
                    }
                    self.layout.persist();
                }
                return;
            }
            MaterialMetrics => {
                let variants = self
                    .scene
                    .objects
                    .iter()
                    .filter_map(|o| o.surface.graph.as_ref())
                    .collect::<std::collections::HashSet<_>>();
                let m = self
                    .scene
                    .objects
                    .get(self.sel)
                    .and_then(|o| o.surface.pbr)
                    .unwrap_or_default();
                self.status = format!(
                    "{} graphs / {} baked / {} area samples / scatter {} / glass {}",
                    variants.len(),
                    self.frame.cached_graphs(),
                    [1, 4, 16][m.quality.min(2) as usize],
                    m.scatter,
                    m.transmission
                );
                return;
            }
            GraphZoom => {
                self.graph_zoom = !self.graph_zoom;
                return;
            }
            GraphExport => {
                if let Some(o) = self.scene.objects.get(self.sel)
                    && let Some(graph) = &o.surface.graph
                {
                    let path = format!("project-data/material-{}.wgsl", o.id);
                    self.status = match graph.wgsl().map_err(io::Error::other).and_then(|code| {
                        fs::create_dir_all("project-data")?;
                        recovery::replace(&path, code.as_bytes())
                    }) {
                        Ok(()) => format!("Generated {path}"),
                        Err(e) => e.to_string(),
                    };
                } else {
                    self.status = "Choose a material preset first".into();
                }
                return;
            }
            LightingPage => {
                self.lighting_page = !self.lighting_page;
                return;
            }
            Playground => {
                self.replace_scene(
                    openworld_engine::runtime::playground(),
                    "Physics playground / F5".into(),
                );
                self.center = [0., 2., -9.];
                self.zoom = 18.;
                self.catalog.resolve(&self.lib, &self.scene);
                return;
            }
            Courier => {
                self.replace_scene(
                    openworld_engine::courier::scene(),
                    "Neon Courier  /  F5 to explore".into(),
                );
                self.center = [0., 1., -10.];
                self.angle = 0.;
                self.zoom = 21.;
                self.catalog.resolve(&self.lib, &self.scene);
                return;
            }
            Bay => {
                self.replace_scene(
                    openworld_engine::bay::scene(),
                    "Meridian Bay   /   F5 to drive".into(),
                );
                self.center = [0., 1., -12.];
                self.angle = 0.;
                self.zoom = 18.;
                self.catalog.resolve(&self.lib, &self.scene);
                return;
            }
            Gallery => {
                self.replace_scene(
                    levels::gallery(),
                    "Light gallery   /   Live GI   /   Undo to return".into(),
                );
                self.center = [0., 2.15, -10.];
                self.angle = 0.;
                self.fly.pitch = 0.19;
                self.frame.perspective = true;
                self.frame.diagnostic = 0;
                self.frame.collision_view = false;
                self.material = true;
                self.game_tab = false;
                self.lighting_page = true;
                self.sel = 1;
                self.catalog.resolve(&self.lib, &self.scene);
                self.act(Dock(4));
                let height = (self.layout.window.1 - self.layout.size().1 - 94).max(240);
                self.zoom = height as f64 * 1.25 / 13.6;
                return;
            }
            BakeGi | PathCapture => {
                self.start_lighting(matches!(a, PathCapture));
                return;
            }
            Lab => {
                self.replace_scene(levels::lab(), "Material Lab   /   Undo to return".into());
                self.center = [0., 1.4, -16.];
                self.angle = 0.;
                self.zoom = 29.;
                self.fly.pitch = 0.78;
                self.material = true;
                self.game_tab = false;
                self.lighting_page = true;
                self.sel = 9;
                self.catalog.resolve(&self.lib, &self.scene);
                return;
            }
            MaterialTab(show) => {
                self.lighting_page = false;
                self.game_tab = false;
                self.material = show;
                return;
            }
            Levels => {
                self.layout.detached = false;
                self.layout.dock = 0;
                self.layout.persist();
                self.browser = true;
                self.levels.show = !self.levels.show;
                self.levels.refresh();
                return;
            }
            Demo | District if self.loading.is_some() => {
                self.status = "Wait for assets to load".into();
                return;
            }
            District => {
                self.replace_scene(
                    levels::district(&self.lib),
                    "City run loaded  /  Undo to return".into(),
                );
                return;
            }
            Demo => {
                self.replace_scene(
                    levels::demo(&self.lib),
                    "Demo loaded  /  Undo to return".into(),
                );
                return;
            }
            Blank => {
                self.replace_scene(
                    Scene {
                        irradiance: None,
                        version: 1,
                        game: openworld_engine::runtime::Game {
                            free_camera: true,
                            ..Default::default()
                        },
                        road: false,
                        objects: vec![],
                    },
                    "New scene  /  Undo to return".into(),
                );
                return;
            }
            Load(i) => {
                self.load_level(i);
                return;
            }
            NextLevel(d) => {
                self.levels.page = self.levels.page.saturating_add_signed(d);
                return;
            }
            ApplyText(input::Field::Snapshot) => {
                self.status = match self.levels.snapshot(&self.scene, self.text.trim()) {
                    Ok(()) => "Snapshot saved".into(),
                    Err(e) => format!("Snapshot: {e}"),
                };
                return;
            }
            Issue => {
                let n = self.lib.errors.len() + self.catalog.missing.len();
                if n > 0 {
                    let i = self.catalog.error % n;
                    self.status = format!(
                        "{}/{}  {}",
                        i + 1,
                        n,
                        self.lib
                            .errors
                            .iter()
                            .chain(&self.catalog.missing)
                            .nth(i)
                            .unwrap()
                    );
                    self.catalog.error = (i + 1) % n
                }
                return;
            }
            CancelLoad => {
                if self.loading.is_some() {
                    self.cancel
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    self.status = "Cancelling load".into();
                }
                return;
            }
            RestoreAssets => {
                if self.loading.is_some() {
                    self.status = "Wait for asset refresh".into();
                    return;
                }
                let result = assets::restore_sources(
                    Path::new(assets::ROOT),
                    Path::new("project-data/.studio/derived-v1"),
                    &self.scene,
                    &self.lib,
                );
                self.refresh();
                self.status = match result {
                    Ok((count, missing)) => {
                        format!("Restored {count} files / {missing} unavailable")
                    }
                    Err(e) => format!("Restore stopped: {e}"),
                };
                return;
            }
            Refresh => {
                self.refresh();
                return;
            }
            Step => {
                self.step = if self.step == 0.5 {
                    1.
                } else if self.step == 1. {
                    0.1
                } else {
                    0.5
                };
                return;
            }
            Filter(i) => {
                self.layout.dock = 0;
                self.levels.show = false;
                self.browser = true;
                self.filter = i;
                self.page = 0;
                return;
            }
            Page(d) => {
                self.page = self.page.saturating_add_signed(d);
                return;
            }
            ToggleBrowser if self.layout.dock != 0 => {
                self.act(Dock(0));
                return;
            }
            ToggleBrowser => {
                if self.levels.show {
                    self.levels.show = false;
                    self.browser = true
                } else {
                    self.browser = !self.browser;
                }
                return;
            }
            Home => {
                self.center = [0., 4., -16.];
                self.angle = 0.55;
                self.fly.pitch = 0.6_f64.asin();
                self.zoom = 13.;
                return;
            }
            #[cfg(windows)]
            Import => {
                self.request_import = true;
                return;
            }
            Folder => {
                self.status = match package::folder() {
                    Ok(()) => "Copy assets here, then Refresh".into(),
                    Err(e) => e.to_string(),
                };
                return;
            }
            Build => {
                self.status = match package::build(&self.scene, &self.lib) {
                    Ok(p) => format!("Built {p}"),
                    Err(e) => format!("Build: {e}"),
                };
                return;
            }
            Redo | Undo => {
                let (src, dst) = if matches!(a, Redo) {
                    (&mut self.redo, &mut self.history)
                } else {
                    (&mut self.history, &mut self.redo)
                };
                if let Some(s) = src.pop() {
                    dst.push(std::mem::replace(&mut self.scene, s));
                    self.sel = self.sel.min(self.scene.objects.len().saturating_sub(1));
                    self.dirty = true;
                    self.levels.pending = true;
                    self.status = if self.scene.irradiance.is_some() {
                        "Static GI   /   Bake again after lighting or geometry edits"
                    } else {
                        "Edited"
                    }
                    .into()
                }
                return;
            }
            RecallCollection(i) => {
                let Some(obj) = self.scene.objects.get(i) else {
                    return;
                };
                let name = &obj.surface.collection;
                let mut ids = self.scene.objects.iter().enumerate().filter(|(_, o)| {
                    o.surface.collection == *name && !o.surface.locked && !o.surface.hidden
                });
                if let Some((idx, o)) = ids.next() {
                    self.sel = idx;
                    self.marked.clear();
                    self.marked.insert(o.id);
                    self.marked.extend(ids.map(|(_, o)| o.id));
                    self.status = format!("{} / {} selected", name, self.marked.len());
                } else {
                    self.status = "No editable collection members".into();
                }
                return;
            }
            RecallGroup(n) | RecallLayer(n) => {
                let mut matches = self.scene.objects.iter().enumerate().filter(|(_, o)| {
                    !o.surface.hidden
                        && !o.surface.locked
                        && if matches!(a, RecallLayer(_)) {
                            o.surface.layer == n
                        } else {
                            o.surface.groups & (1 << n) != 0
                        }
                });
                self.marked.clear();
                if let Some((i, o)) = matches.next() {
                    self.sel = i;
                    self.marked.insert(o.id);
                    self.marked.extend(matches.map(|(_, o)| o.id));
                }
                self.status = format!("{} editable members", self.marked.len());
                return;
            }
            JumpParent => {
                if let Some(id) = self.scene.objects.get(self.sel).and_then(|o| o.parent)
                    && let Some(i) = self.scene.objects.iter().position(|o| o.id == id)
                {
                    self.sel = i;
                    self.scroll = i.saturating_sub(2);
                    self.marked.clear();
                    self.status = format!("Parent   {}", self.scene.objects[i].name);
                } else {
                    self.status = "No parent".into();
                }
                return;
            }
            Mark | ClearMarks => {
                if matches!(a, ClearMarks) {
                    self.marked.clear();
                } else if let Some(o) = self.scene.objects.get(self.sel)
                    && !self.marked.remove(&o.id)
                {
                    self.marked.insert(o.id);
                }
                self.status = format!("{} marked / arrow keys edit group", self.marked.len());
                return;
            }
            Select(i) => {
                if i < self.scene.objects.len() {
                    self.sel = i
                }
                return;
            }
            _ => (),
        }
        let before_sel = self.sel;
        let old = self.scene.clone();
        match a {
            Save => {
                self.status = match recovery::save_project(&self.scene, self.scene_path()) {
                    Ok(()) => {
                        self.dirty = false;
                        self.levels.pending = false;
                        "Saved".into()
                    }
                    Err(e) => e.to_string(),
                };
                return;
            }
            Focus => {
                if let Some(o) = self.scene.objects.get(self.sel) {
                    self.center = o.position;
                    self.zoom = (self.perf.output.1 as f64 * 0.4
                        / o.scale.into_iter().fold(0.1, f64::max))
                    .clamp(2., 100.);
                }
                return;
            }
            ApplyText(input::Field::Wiring) => {
                let Some(o) = self.scene.objects.get_mut(self.sel) else {
                    return;
                };
                match openworld_engine::graph::Graph::parse_wiring(&self.text) {
                    Ok(g) => {
                        o.surface.graph = Some(g);
                        self.scene.version = 3;
                    }
                    Err(e) => {
                        self.status = e;
                        self.field = Some(input::Field::Wiring);
                        return;
                    }
                }
            }
            ApplyText(f) => {
                if let Err(msg) = self.apply_text(f) {
                    self.status = msg.into();
                    return;
                }
            }
            Relink => self.catalog.relink(&mut self.scene),
            Replace(i) => {
                if let (Some(o), Some(it)) =
                    (self.scene.objects.get_mut(self.sel), self.lib.items.get(i))
                    && matches!(*it.data, Data::Model(_))
                {
                    o.asset = Some(it.id.clone());
                }
            }
            SetBehavior(kind) => {
                if kind == Behavior::Drop {
                    self.scene.version = 3;
                }
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    o.behavior = kind
                }
            }
            FreeCamera => self.scene.game.free_camera = !self.scene.game.free_camera,
            SetSpawn => {
                self.scene.game.spawn = [
                    self.center[0],
                    self.center[2],
                    self.angle.to_degrees().rem_euclid(360.),
                ]
            }
            ResetSpawn => self.scene.game.spawn = [0.; 3],
            ResetTool => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    match self.tool {
                        Tool::Move => o.position = [0., o.scale[1] / 2., 0.],
                        Tool::Scale => {
                            o.scale = match o.asset.as_ref().and_then(|k| self.lib.get(k)) {
                                Some(Data::Model(m)) => m.size,
                                _ => [2.; 3],
                            }
                        }
                        Tool::Rotate => {
                            o.rotation = 0.;
                            o.tilt = [0.; 2]
                        }
                    }
                }
            }
            Road => self.scene.road = !self.scene.road,
            ToggleCollision => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    o.surface.collision = !o.surface.collision
                }
            }
            LockObject | HideObject | Isolate | ShowAll => {
                let active = self.scene.objects.get(self.sel).map(|o| o.id);
                if active.is_none() {
                    return;
                }
                for o in &mut self.scene.objects {
                    match a {
                        LockObject if Some(o.id) == active => o.surface.locked = !o.surface.locked,
                        HideObject if Some(o.id) == active => o.surface.hidden = !o.surface.hidden,
                        Isolate => {
                            o.surface.hidden = Some(o.id) != active && !self.marked.contains(&o.id)
                        }
                        ShowAll => o.surface.hidden = false,
                        _ => (),
                    }
                }
            }
            GiOff | LiveGi => {
                if matches!(a, LiveGi) {
                    self.scene.version = 3;
                }
                self.scene.game.live_gi = matches!(a, LiveGi);
                self.scene.irradiance = None;
            }
            Hour(h) => {
                self.scene.version = 3;
                self.scene.game.hour = h;
            }
            Kelvin(k) => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    self.scene.version = 3;
                    o.surface.pbr.get_or_insert_default().kelvin = k;
                }
            }
            SunShadows => {
                self.scene.game.sun_shadows = !self.scene.game.sun_shadows;
            }
            Collect | Uncollect => {
                let label = if matches!(a, Collect) {
                    self.text
                        .trim()
                        .split_once(' ')
                        .map_or("", |(_, s)| s.trim())
                } else {
                    ""
                };
                if label.is_empty() && matches!(a, Collect) {
                    return;
                }
                for (i, o) in self.scene.objects.iter_mut().enumerate() {
                    if (i == self.sel || self.marked.contains(&o.id))
                        && !o.surface.hidden
                        && !o.surface.locked
                    {
                        o.surface.collection = label.to_owned();
                    }
                }
            }
            ToggleLayer(n) => {
                let hide = self
                    .scene
                    .objects
                    .iter()
                    .any(|o| o.surface.layer == n && !o.surface.hidden && !o.surface.locked);
                for o in &mut self.scene.objects {
                    if o.surface.layer == n && !o.surface.locked {
                        o.surface.hidden = hide;
                    }
                }
            }
            SaveGroup(n) | SetLayer(n) => {
                for (i, o) in self.scene.objects.iter_mut().enumerate() {
                    if o.surface.locked || o.surface.hidden {
                        continue;
                    }
                    let member = i == self.sel || self.marked.contains(&o.id);
                    if matches!(a, SetLayer(_)) {
                        if member {
                            o.surface.layer = n;
                        }
                    } else if member {
                        o.surface.groups |= 1 << n;
                    } else {
                        o.surface.groups &= !(1 << n);
                    }
                }
            }
            Rebound(n) | CollisionGroup(n) => {
                for (i, o) in self.scene.objects.iter_mut().enumerate() {
                    if (i == self.sel || self.marked.contains(&o.id))
                        && !o.surface.locked
                        && !o.surface.hidden
                    {
                        if matches!(a, Rebound(_)) {
                            o.surface.rebound = n;
                        } else {
                            o.surface.collision_group = n;
                        }
                    }
                }
            }
            Pivot => {
                let Some(o) = self.scene.objects.get_mut(self.sel) else {
                    return;
                };
                let coords = self
                    .text
                    .split_whitespace()
                    .skip(1)
                    .map(str::parse::<f64>)
                    .collect::<Result<Vec<_>, _>>();
                match coords.as_deref() {
                    Ok([x, y, z]) => o.surface.pivot = Some([*x, *y, *z]),
                    Ok([]) => o.surface.pivot = None,
                    _ => {
                        self.status = "Use pivot X Y Z, for example pivot 0 -0.5 0".into();
                        return;
                    }
                }
            }
            VertexSnap | MeshSnap => {
                let Some(p) =
                    render::snap_target(&self.scene, &self.lib, self.sel, matches!(a, VertexSnap))
                else {
                    self.status = "No visible snap target".into();
                    return;
                };
                self.scene.objects[self.sel].position = p;
            }
            GroundSnap => {
                let Some(o) = self.scene.objects.get(self.sel) else {
                    return;
                };
                let half = o.collision_size()[1] * 0.5;
                let mut start = o.position;
                start[1] -= half;
                let dy = start[1].max(0.);
                let hit = self.scene.cast_boxes(start, [0., -dy, 0.], 0., Some(o.id));
                self.scene.objects[self.sel].position[1] =
                    half + dy * (1. - hit.map_or(1., |(_, t)| t));
            }
            Align(axis) => {
                let Some(root) = self.scene.objects.get(self.sel) else {
                    return;
                };
                let v = root.position[axis];
                for o in &mut self.scene.objects {
                    if self.marked.contains(&o.id) && !o.surface.locked && !o.surface.hidden {
                        o.position[axis] = v;
                    }
                }
            }
            AttachMarked => {
                let Some(root) = self.scene.objects.get(self.sel) else {
                    return;
                };
                let id = root.id;
                let mut changed = false;
                for o in &mut self.scene.objects {
                    if o.id != id && self.marked.contains(&o.id) && o.parent != Some(id) {
                        o.parent = Some(id);
                        changed = true;
                    }
                }
                if !changed {
                    self.status =
                        "Mark children first, then select the parent in the Outliner".into();
                    return;
                }
                self.scene.version = self.scene.version.max(2);
            }
            DetachParent => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    o.parent = None
                }
            }
            Family(sign) => {
                let Some(root) = self.scene.objects.get(self.sel) else {
                    return;
                };
                let mut ids = std::collections::HashSet::from([root.id]);
                let Ok(tree) = ridgeline_kernel::Hierarchy::build(
                    self.scene.objects.iter().map(|o| (o.id, o.parent)),
                ) else {
                    return;
                };
                for (i, p) in tree.order {
                    if ids.contains(&self.scene.objects[p].id) {
                        ids.insert(self.scene.objects[i].id);
                    }
                }
                for o in &mut self.scene.objects {
                    if ids.contains(&o.id) && !o.surface.locked && !o.surface.hidden {
                        o.position[0] += self.step * sign as f64;
                    }
                }
            }
            Wire(src, dst, port) => {
                let Some(graph) = self
                    .scene
                    .objects
                    .get_mut(self.sel)
                    .and_then(|o| o.surface.graph.as_mut())
                else {
                    return;
                };
                match nodes::connect(graph, src, dst, port) {
                    Ok(next) => *graph = next,
                    Err(e) => {
                        self.status = e;
                        return;
                    }
                }
            }
            GraphEdit(op) => {
                use openworld_engine::graph::{Graph, Node::*};
                let Some(o) = self.scene.objects.get_mut(self.sel) else {
                    self.status = "Select an object first".into();
                    return;
                };
                let mut graph = o.surface.graph.clone().unwrap_or_else(|| Graph::preset(0));
                if graph.version == 2 && (4..=8).contains(&op) {
                    return;
                }
                if op == 9 {
                    o.surface.graph = None;
                } else {
                    match op {
                        0..=3 => {
                            graph = Graph::preset(op);
                            let m = o.surface.pbr.get_or_insert_default();
                            m.metallic = [0.1, 0.72, 0., 0.][op as usize];
                            m.roughness = [0.15, 0.31, 0.2, 0.84][op as usize];
                            o.surface.tint = None;
                        }
                        4 => {
                            if let UV(k) = graph.nodes[0] {
                                graph.nodes[0] = UV(if k >= 32 { 1 } else { k * 2 });
                            }
                        }
                        5 => {
                            graph.nodes[1] = match graph.nodes[1] {
                                Noise(_) => Bands(0),
                                Bands(_) => Checker(0),
                                _ => Noise(0),
                            }
                        }
                        6 => graph.nodes.swap(2, 3),
                        7 => {
                            graph.nodes[5] = match graph.nodes[5] {
                                Output(4) => Output(2),
                                Output(2) => Output(3),
                                _ => Output(4),
                            }
                        }
                        8 => graph.nodes[4] = Mix(2, 3, 5),
                        _ => return,
                    }
                    if let Err(e) = graph.validate() {
                        self.status = e;
                        return;
                    }
                    self.scene.version = 3;
                    o.surface.graph = Some(graph);
                }
            }
            FinishToggle | CycleLamp | Sphere | Address | Alpha => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    self.scene.version = self.scene.version.max(2);
                    if matches!(a, FinishToggle) && o.surface.pbr.is_some() {
                        o.surface.pbr = None;
                    } else {
                        let m = o.surface.pbr.get_or_insert_default();
                        match a {
                            CycleLamp => m.light = m.light.next(),
                            Sphere => m.sphere = !m.sphere,
                            Address => m.clamp = !m.clamp,
                            Alpha => m.opaque = !m.opaque,
                            _ => (),
                        }
                    }
                }
            }
            Normal(index) => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    o.surface.normal = if let Some(i) = index {
                        let Some(item) = self
                            .lib
                            .items
                            .get(i)
                            .filter(|it| matches!(*it.data, Data::Image(_)))
                        else {
                            return;
                        };
                        o.surface.pbr.get_or_insert_default();
                        self.scene.version = 3;
                        Some(item.id.clone())
                    } else {
                        None
                    };
                }
            }
            Coat | Anisotropic | Transmission | Scatter | AreaQuality => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    self.scene.version = 3;
                    let m = o.surface.pbr.get_or_insert_default();
                    match a {
                        Coat => m.coat = !m.coat,
                        Anisotropic => m.anisotropic = !m.anisotropic,
                        Transmission => m.transmission = !m.transmission,
                        Scatter => m.scatter = !m.scatter,
                        _ => m.quality = (m.quality + 1) % 3,
                    }
                }
            }
            ResetMaterial => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    o.surface.graph = None;
                    o.surface.pbr = None;
                    o.surface.normal = None;
                    o.surface.tint = None;
                    o.surface.uv = [1.; 2];
                    o.texture = None
                }
            }
            ClearTexture => {
                if let Some(o) = self.scene.objects.get_mut(self.sel) {
                    o.texture = None
                }
            }
            Add | Duplicate | Use(_) => {
                let id = self
                    .scene
                    .objects
                    .iter()
                    .map(|o| o.id)
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .unwrap_or_else(|| {
                        (1..)
                            .find(|i| self.scene.objects.iter().all(|o| o.id != *i))
                            .unwrap()
                    });
                let mut obj = Object {
                    parent: None,
                    id,
                    name: format!("Cube {id}"),
                    position: [self.center[0], 1., self.center[2]],
                    rotation: 0.,
                    tilt: [0.; 2],
                    scale: [2.; 3],
                    asset: None,
                    texture: None,
                    surface: Default::default(),
                    behavior: Default::default(),
                    rate: 90.,
                };
                let mut add = true;
                match a {
                    Duplicate => {
                        let Some(o) = self.scene.objects.get(self.sel) else {
                            return;
                        };
                        obj = o.clone();
                        obj.id = id;
                        obj.name = format!("{} {id}", o.name.chars().take(40).collect::<String>());
                        obj.position[0] += o.scale[0] + self.step
                    }
                    Use(i) => {
                        let Some(it) = self.lib.items.get(i) else {
                            return;
                        };
                        match &*it.data {
                            Data::Model(m) => {
                                obj.asset = Some(it.id.clone());
                                obj.name = it
                                    .path
                                    .file_stem()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .chars()
                                    .take(48)
                                    .collect();
                                obj.scale = m.size;
                                obj.position[1] = m.size[1] * 0.5
                            }
                            Data::Image(_) => {
                                let Some(o) = self.scene.objects.get_mut(self.sel) else {
                                    self.status = "Select an object first".into();
                                    return;
                                };
                                o.texture = Some(it.id.clone());
                                add = false
                            }
                        }
                    }
                    _ => (),
                }
                if add {
                    self.sel = self.scene.objects.len();
                    self.scroll = self.sel.saturating_sub(3);
                    self.scene.objects.push(obj);
                }
            }
            Delete if self.sel < self.scene.objects.len() => {
                let removed = self.scene.objects.remove(self.sel);
                for o in &mut self.scene.objects {
                    if o.parent == Some(removed.id) {
                        o.parent = None;
                    }
                }
                self.sel = self.sel.saturating_sub(1)
            }
            Edit(i, d) => {
                for (idx, o) in self.scene.objects.iter_mut().enumerate() {
                    if (idx != self.sel && !self.marked.contains(&o.id))
                        || o.surface.locked
                        || o.surface.hidden
                    {
                        continue;
                    }
                    match i {
                        0..=2 => o.position[i] += d * self.step,
                        3..=5 => o.scale[i - 3] = (o.scale[i - 3] + d * self.step).max(0.1),
                        7 | 8 => o.tilt[i - 7] = (o.tilt[i - 7] + d * 15.).rem_euclid(360.),
                        _ => o.rotation = (o.rotation + d * 15.).rem_euclid(360.),
                    }
                }
            }
            _ => return,
        }
        if matches!(
            a,
            Edit(..)
                | ResetTool
                | ApplyText(input::Field::Number(_))
                | VertexSnap
                | MeshSnap
                | GroundSnap
        ) && let Err(e) = self.scene.propagate_edits(&old)
        {
            self.scene = old;
            self.status = e;
            return;
        }
        if !matches!(
            a,
            LockObject | HideObject | Isolate | ShowAll | ToggleLayer(_)
        ) && old.objects.iter().enumerate().any(|(idx, o)| {
            let shifted = matches!(a, Delete) && idx > before_sel;
            (o.surface.locked || o.surface.hidden)
                && self.scene.objects.get(idx - usize::from(shifted)) != Some(o)
        }) {
            self.scene = old;
            self.sel = before_sel;
            self.status = "Unlock or reveal protected objects first".into();
            return;
        }
        if let Err(e) = self.scene.validate() {
            self.sel = before_sel;
            self.scene = old;
            self.status = e.to_string();
            return;
        }
        if old == self.scene {
            return;
        }
        if self.history.len() == 64 {
            self.history.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.levels.pending = true;
        if matches!(a, AttachMarked) {
            self.marked.clear();
        }
        if matches!(a, Delete) {
            self.marked.remove(&old.objects[before_sel].id);
        }
        self.history.push(old);
        self.status = if self.scene.irradiance.is_some() {
            "Static GI   /   Bake again after lighting or geometry edits"
        } else {
            "Edited"
        }
        .into()
    }
    fn frame_period(&self) -> std::time::Duration {
        let live = if let Some(p) = &self.planet {
            p.active()
        } else {
            self.stats
                || self.repaint
                || self.fly.anchor.is_some()
                || self.drag.is_some()
                || self.runtime.as_ref().is_some_and(|rt| !rt.paused)
        };
        if !live {
            std::time::Duration::from_millis(32)
        } else if self.limit == 0 {
            std::time::Duration::ZERO
        } else {
            std::time::Duration::from_secs_f64(1. / self.limit as f64)
        }
    }
    fn tick(&mut self, key: impl Fn(u8) -> f64, ctrl: bool) {
        let dt = self.last.elapsed().as_secs_f64().min(0.1);
        self.last = Instant::now();
        if self.board.open {
            return;
        }
        if let Some(p) = &mut self.planet {
            p.tick(dt, key);
            return;
        }
        let x = key(b'D') - key(b'A');
        if ctrl || self.field.is_some() || self.drag.is_some() || self.inspect.is_some() {
            return;
        }
        let z = key(b'W') - key(b'S');
        if let Some(d) = &mut self.runtime {
            if d.paused {
                return;
            }
            if let Some(r) = d.street_mut() {
                r.sprint = key(16) > 0.;
                r.vertical = key(40) - key(38);
                if key(74) > 0. && !r.driving && r.pos[1] == 0. {
                    r.jump = 6.;
                }
            }
            if let Some(car) = &mut d.car
                && let Some(run) = &mut car.run
            {
                run.thrust = key(16) > 0.;
                run.slide = key(b'E') > 0.;
            }
            self.acc += dt;
            while self.acc >= openworld_engine::STEP {
                d.step(
                    &Input {
                        throttle: z,
                        steering: x,
                    },
                    key(b'E') - key(b'Q'),
                );
                self.acc -= openworld_engine::STEP
            }
        } else {
            if self.fly.anchor.is_some() {
                self.fly.path = None;
                self.flight_step(x, z, key(b'E') - key(b'Q'), dt, key(16) > 0.);
                return;
            }
            if self.fly.path.is_some() {
                self.path_step(dt);
                return;
            }
            let x = key(b'L') - key(b'J');
            let z = key(b'I') - key(b'K');
            self.repaint |= x != 0. || z != 0. || key(b'O') != key(b'U');
            self.angle += (key(b'O') - key(b'U')) * dt * 1.6;
            let (s, c) = self.angle.sin_cos();
            self.center[0] += (x * c + z * s) * dt * 320. / self.zoom;
            self.center[2] += (x * s - z * c) * dt * 320. / self.zoom;
        }
    }
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
#[test]
fn edit_and_play() {
    let mut app = Studio::new(Scene::default());
    let original = app.scene.clone();
    app.act(Action::Add);
    app.act(Action::Edit(0, 1.));
    assert_eq!(app.scene.objects[3].position[0], 0.5);
    app.act(Action::Play);
    app.act(Action::Delete);
    assert_eq!(app.scene.objects.len(), 4);
    app.act(Action::Play);
    app.act(Action::Undo);
    app.act(Action::Undo);
    assert_eq!(app.scene, original)
}

#[cfg(windows)]
#[test]
fn native_window() {
    main()
}

#[test]
fn roundtrip() {
    let p = std::env::temp_dir().join(format!("studio-test-{}.json", std::process::id()));
    let path = p.to_str().unwrap();
    let mut s = Scene::default();
    save(&s, path).unwrap();
    s.objects[0].rotation = 45.;
    save(&s, path).unwrap();
    assert_eq!(load(path).unwrap(), s);
    fs::remove_file(p).unwrap();
}
#[test]
fn scene_to_player() {
    let dir = std::env::temp_dir().join(format!(
        "openworld-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let assets = dir.join("input");
    starter::seed(&assets).unwrap();
    let mut app = Studio::new(Scene::default());
    app.lib = Library::scan(&assets);
    let index = |name: &str| {
        app.lib
            .items
            .iter()
            .position(|t| t.name.ends_with(name))
            .unwrap()
    };
    let (cabin, brick) = (index("Cabin.obj"), index("Brick.png"));
    app.act(Action::Use(cabin));
    app.act(Action::Use(brick));
    let obj = app.scene.objects.last().unwrap();
    assert!(obj.texture.is_some() && obj.asset.is_some());
    let out = dir.join("player");
    let exe = dir.join("mock");
    fs::write(&exe, b"test").unwrap();
    package::export(&app.scene, &app.lib, &out, &exe).unwrap();
    let scene = load(out.join(PATH).to_str().unwrap()).unwrap();
    assert_eq!(scene, app.scene);
    let lib = Library::scan(&out.join(assets::ROOT));
    assert_eq!(lib.items.len(), 2);
    assert!(out.join("player.mode").exists());
    let mut frame = render::Frame::default();
    frame.scene(
        (300, 200),
        &scene,
        &lib,
        ([0., 4., -16.], 0.5, 20.),
        None,
        None,
    );
    assert!(frame.ids.contains(&4));
    assert!(frame.culled > 0);
    assert!(
        frame
            .rgb
            .iter()
            .zip(&frame.ids)
            .any(|(&rgb, &id)| id == 4 && (rgb >> 16) > (rgb & 255) * 2)
    );
    app.act(Action::Undo);
    assert_eq!(app.scene.objects.last().unwrap().texture, None);
    app.act(Action::Redo);
    assert_eq!(app.scene, scene);
    fs::write(&app.lib.items[cabin].path, b"changed").unwrap();
    assert!(package::export(&scene, &app.lib, &dir.join("stale"), &exe).is_err());
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn picking_drag_and_numeric_input() {
    let mut app = Studio::new(Scene::default());
    app.frame.scene(
        (600, 400),
        &app.scene,
        &app.lib,
        (app.center, app.angle, app.zoom),
        None,
        None,
    );
    let i = app.frame.ids.iter().position(|&id| id == 2).unwrap();
    let (x, y) = ((i % 600) as i32, (i / 600) as i32);
    let before = app.scene.clone();
    app.click(x, y);
    assert_eq!(app.sel, 1);
    app.motion(x + 50, y, false);
    app.motion(x + 70, y, false);
    assert_ne!(app.scene, before);
    app.act(Action::Undo);
    assert_eq!(app.scene, before);
    app.act(Action::Field(Field::Number(1)));
    for c in "4,25\r".chars() {
        app.type_char(c)
    }
    assert_eq!(app.scene.objects[1].position[1], 4.25);
    app.act(Action::Field(Field::Find));
    app.type_char('f');
    assert_eq!(app.query, "f");
}
#[test]
fn nearer_surface_wins_regardless_of_order() {
    let mut scene = Scene::default();
    scene.objects.truncate(2);
    for o in &mut scene.objects {
        o.scale = [1.; 3];
        o.position = [0.; 3]
    }
    scene.objects[0].position = [0., 3., 4.];
    let mut frame = render::Frame::default();
    for expected in [1, 2] {
        frame.scene(
            (100, 100),
            &scene,
            &Library::default(),
            ([0.; 3], 0., 15.),
            None,
            None,
        );
        assert_eq!(frame.ids[5050], expected);
        scene.objects.reverse()
    }
}
#[test]
#[ignore = "local CPU render measurements"]
fn measure() {
    let mut f = render::Frame::default();
    let s = Scene::default();
    let lib = Library::default();
    let car = Drive::new(0.);
    for play in [None, Some(&car)] {
        let mut ms = vec![];
        for n in 0..31 {
            let start = Instant::now();
            f.scene(
                (1280, 720),
                &s,
                &lib,
                ([0.; 3], n as f64 * 0.03, 16.),
                None,
                play,
            );
            std::hint::black_box(&f.rgb);
            ms.push(start.elapsed().as_secs_f64() * 1000.)
        }
        ms.sort_by(f64::total_cmp);
        println!(
            "Play {}: median {:.2} ms, p95 {:.2} ms",
            play.is_some(),
            ms[15],
            ms[29]
        );
    }
}

#[test]
#[ignore = "local textured editor benchmark"]
fn measure_editor() {
    let root = Path::new("target/bench/assets");
    starter::seed(root).unwrap();
    let lib = Library::scan(root);
    println!(
        "fixed 1480x720, 1 warmup + 64 samples, deterministic geometry, camera yaw 0.30..0.60, no RNG"
    );
    for scene in [levels::demo(&lib), levels::district(&lib)] {
        let mut f = render::Frame::editor();
        for scale in [100, 75] {
            let mut times = vec![];
            for i in 0..65 {
                let start = Instant::now();
                f.scene(
                    (1480 * scale / 100, 720 * scale / 100),
                    &scene,
                    &lib,
                    (
                        [0., 3., -16.],
                        0.3 + (i % 16) as f64 * 0.02,
                        0.24 * scale as f64,
                    ),
                    Some(0),
                    None,
                );
                std::hint::black_box(&f.rgb);
                if i > 0 {
                    times.push(start.elapsed().as_secs_f64() * 1000.);
                }
            }
            times.sort_by(f64::total_cmp);
            println!(
                "buffer bytes {} asset bytes {}",
                f.buffer_bytes(),
                lib.bytes
            );
            println!(
                "{} objects {scale}% median {:.2} ms p95 {:.2} ms",
                scene.objects.len(),
                times[32],
                times[60]
            );
        }
    }
}
#[test]
fn city_play_here_and_restore() {
    let scene = levels::district(&Library::default());
    scene.validate().unwrap();
    assert_eq!(scene.objects.len(), 260);
    let mut a = Studio::new(scene.clone());
    a.perf.output = (1280, 720);
    a.frame.perspective = false;
    let original = (a.center, a.angle, a.zoom);
    let [x, z, _] = a.camera_spawn();
    a.act(Action::PlayHere);
    assert_eq!(a.runtime.as_ref().unwrap().total, 40);
    assert_eq!(
        a.runtime.as_ref().unwrap().car.as_ref().unwrap().position,
        [x, 0.55, z]
    );
    a.act(Action::Pause);
    a.act(Action::Advance);
    assert_eq!(a.runtime.as_ref().unwrap().steps, 1);
    a.wheel(800, true);
    a.act(Action::Restart);
    assert_eq!(a.runtime.as_ref().unwrap().steps, 0);
    assert_eq!(
        a.runtime.as_ref().unwrap().car.as_ref().unwrap().position,
        [x, 0.55, z]
    );
    a.act(Action::Play);
    assert_eq!(a.scene, scene);
    assert!(!a.frame.perspective);
    assert_eq!(original, (a.center, a.angle, a.zoom));
    a.act(Action::Play);
    assert_eq!(
        a.runtime.as_ref().unwrap().car.as_ref().unwrap().position,
        [0., 0.55, 0.]
    );
}

#[test]
fn active_frame_limits() {
    let mut a = Studio::new(Scene::default());
    a.repaint = false;
    assert!(!a.frame_period().is_zero());
    a.act(Action::Stats);
    for hz in [0, 144, 120, 60, 0] {
        assert_eq!(a.limit, hz);
        assert_eq!(a.frame_period().is_zero(), hz == 0);
        a.act(Action::FrameLimit);
    }
}

#[test]
fn cancel_does_not_replace_assets() {
    let mut app = Studio::new(Scene::default());
    app.lib.bytes = 42;
    app.loading = Some(std::thread::spawn(Library::default));
    app.act(Action::CancelLoad);
    while app.loading.is_some() {
        app.poll();
        std::thread::yield_now();
    }
    assert_eq!(app.lib.bytes, 42);
    assert_eq!(std::sync::Arc::strong_count(&app.cancel), 1);
}

#[test]
fn outliner_search_preserves_indices_and_history() {
    let mut a = Studio::new(Scene::default());
    a.act(Action::Demo);
    let unchanged = (a.scene.clone(), a.history.len(), a.dirty);
    let i = a.scene.objects.len() - 1;
    let query = format!("#{}", a.scene.objects[i].id);
    a.act(Action::Field(Field::Objects));
    for c in query.chars() {
        a.type_char(c)
    }
    assert_eq!(a.object_matches(), Some(vec![i]));
    a.type_char('\r');
    assert_eq!(a.sel, i);
    a.act(Action::ClearObjects);
    assert!(a.object_matches().is_none());
    a.act(Action::Field(Field::Objects));
    for c in "pInE".chars() {
        a.type_char(c)
    }
    let matches = a.object_matches().unwrap();
    assert!(matches.len() > 1);
    assert!(
        matches
            .iter()
            .all(|&i| a.scene.objects[i].name.to_lowercase().contains("pine"))
    );
    a.type_char('\u{1b}');
    assert!(a.field.is_none() && a.object_matches().is_none());
    assert_eq!(unchanged, (a.scene, a.history.len(), a.dirty));
}
