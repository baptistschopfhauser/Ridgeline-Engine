use super::*;
const CONFIG: &str = "project-data/.studio/layout.json";
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    #[serde(skip)]
    pub window: (i32, i32),
    #[serde(skip)]
    pub active: Option<bool>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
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
        fs::read(CONFIG)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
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
        if self.browser && x < w - 238 && (y - bottom).abs() <= 3 {
            self.layout.active = Some(false);
        } else if y >= 94 && y < bottom && (x - left).abs() <= 3 {
            self.layout.active = Some(true);
        }
        self.layout.active.is_some()
    }
    pub fn end_resize(&mut self) {
        if self.layout.active.take().is_none() || cfg!(test) {
            return;
        }
        let write = || -> io::Result<()> {
            let path = Path::new(CONFIG);
            fs::create_dir_all(path.parent().unwrap())?;
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&tmp, serde_json::to_vec(&self.layout)?)?;
            fs::rename(tmp, path)
        };
        if let Err(e) = write() {
            self.status = format!("Cannot save layout: {e}");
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
        let mut entries: Vec<_> = [
            ("Play from spawn   F5", Play),
            ("Play here   Shift + F5", PlayHere),
            ("Full viewport   F11", Immersive),
            ("Focus selection   F", Focus),
            ("Move   Q", Choose(Tool::Move)),
            ("Scale   W", Choose(Tool::Scale)),
            ("Rotate   E", Choose(Tool::Rotate)),
            ("Add cube", Add),
            ("Duplicate selection", Duplicate),
            ("Reset view", Home),
            ("Reset panel sizes", ResetPanels),
            ("Toggle projection", Perspective),
            ("Performance stats", Stats),
            ("Content browser", ToggleBrowser),
            ("Levels", Levels),
            ("Refresh assets", Refresh),
            ("Undo", Undo),
            ("Redo", Redo),
        ]
        .into_iter()
        .filter(|(label, _)| label.to_lowercase().contains(&needle))
        .map(|(label, a)| (label.to_string(), a))
        .collect();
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
