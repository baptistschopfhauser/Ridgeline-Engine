//! Immutable per-frame input. The backend owns its buffers and hit testing.
use super::{Library, Scene, render::Frame};
use openworld_engine::Drive;
use std::time::{Duration, Instant};
pub struct Camera {
    pub target: [f64; 3],
    pub yaw: f64,
    pub zoom: f64,
    pub pitch: Option<f64>,
    pub perspective: bool,
}
pub struct Snapshot<'a> {
    pub scene: &'a Scene,
    pub assets: &'a Library,
    pub size: (usize, usize),
    pub camera: Camera,
    pub selected: Option<usize>,
    pub drive: Option<&'a Drive>,
    pub pose: Option<([f64; 3], f64)>,
}
pub trait Renderer {
    fn render(&mut self, snapshot: Snapshot<'_>) -> Duration;
    fn pick(&self, output: (usize, usize), x: usize, y: usize) -> Option<usize>;
    fn buffer_bytes(&self) -> usize;
}
impl Renderer for Frame {
    fn render(&mut self, s: Snapshot<'_>) -> Duration {
        let start = Instant::now();
        let c = s.camera;
        self.pitch = c.pitch;
        self.perspective = c.perspective;
        self.drive_pose = s.pose;
        self.scene(
            s.size,
            s.scene,
            s.assets,
            (c.target, c.yaw, c.zoom),
            s.selected,
            s.drive,
        );
        start.elapsed()
    }
    fn pick(&self, (w, h): (usize, usize), x: usize, y: usize) -> Option<usize> {
        let (w, h) = if (w, h) == (0, 0) {
            (self.w, self.h)
        } else {
            (w, h)
        };
        if x >= w || y >= h || self.w == 0 || self.h == 0 {
            return None;
        }
        self.ids
            .get((y * self.h / h) * self.w + x * self.w / w)?
            .checked_sub(1)
            .map(|id| id as usize)
    }
    fn buffer_bytes(&self) -> usize {
        self.allocated_bytes()
    }
}
#[test]
fn scaled_selection_after_resize() {
    let mut f = Frame::editor();
    let s = Scene::default();
    let lib = Library::default();
    for size in [(640, 320), (320, 160), (480, 240)] {
        f.render(Snapshot {
            size,
            scene: &s,
            assets: &lib,
            camera: Camera {
                target: s.objects[0].position,
                yaw: 0.4,
                zoom: 12.,
                pitch: None,
                perspective: true,
            },
            selected: Some(0),
            drive: None,
            pose: None,
        });
        assert_eq!(f.pick((640, 320), 320, 160), Some(0));
        assert_eq!(f.pick((640, 320), 640, 160), None);
        assert!(f.buffer_bytes() >= size.0 * size.1 * 12);
    }
}
