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
#[derive(Default)]
pub struct Presentation {
    size: (usize, usize),
    scaled: Vec<u32>,
    columns: Vec<usize>,
}
impl Presentation {
    pub fn bytes(&self) -> usize {
        self.scaled.capacity() * 4 + self.columns.capacity() * size_of::<usize>()
    }
    fn source<'a>(&'a self, f: &'a Frame) -> &'a [u32] {
        if self.size == (f.w, f.h) {
            &f.rgb
        } else {
            &self.scaled
        }
    }
}
pub trait Renderer {
    fn prepare(&self, target: &mut Presentation, output: (usize, usize));
    fn present(&self, target: &Presentation, g: &super::Canvas, x: i32, y: i32);
    fn region(
        &self,
        target: &Presentation,
        origin: (usize, usize),
        size: (usize, usize),
    ) -> Vec<u32>;

    fn render(&mut self, snapshot: Snapshot<'_>) -> Duration;
    fn pick(&self, output: (usize, usize), x: usize, y: usize) -> Option<usize>;
    fn buffer_bytes(&self) -> usize;
}
impl Renderer for Frame {
    fn prepare(&self, target: &mut Presentation, (w, h): (usize, usize)) {
        target.size = (w, h);
        if (w, h) == (self.w, self.h) || w == 0 || h == 0 {
            return;
        }
        target.scaled.resize(w * h, 0);
        if self.w == 0 || self.h == 0 {
            target.scaled.fill(0);
            return;
        }
        target.columns.clear();
        target.columns.extend((0..w).map(|i| i * self.w / w));
        for (y, row) in target.scaled.chunks_exact_mut(w).enumerate() {
            let base = y * self.h / h * self.w;
            for (p, &x) in row.iter_mut().zip(&target.columns) {
                *p = self.rgb[base + x];
            }
        }
    }
    fn present(&self, target: &Presentation, g: &super::Canvas, x: i32, y: i32) {
        let (w, h) = target.size;
        if w > 0 && h > 0 {
            g.image(x, y, w, h, target.source(self));
        }
    }
    fn region(
        &self,
        target: &Presentation,
        (x, y): (usize, usize),
        (w, h): (usize, usize),
    ) -> Vec<u32> {
        let (width, height) = target.size;
        if x.saturating_add(w) > width || y.saturating_add(h) > height {
            return vec![];
        }
        let src = target.source(self);
        let mut out = Vec::with_capacity(w * h);
        for row in y..y + h {
            let i = row * width + x;
            out.extend_from_slice(&src[i..i + w]);
        }
        out
    }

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

#[test]
fn presentation_tracks_picking() {
    let mut f = Frame::editor();
    let mut target = Presentation::default();
    f.w = 3;
    f.h = 2;
    f.rgb = (1..=6).collect();
    f.ids = (1..=6).collect();
    for size in [(7, 5), (3, 2), (4, 3), (1, 1)] {
        f.prepare(&mut target, size);
        for y in 0..size.1 {
            for x in 0..size.0 {
                let p = f.region(&target, (x, y), (1, 1))[0];
                assert_eq!(f.pick(size, x, y), Some(p as usize - 1));
            }
        }
        assert!(f.region(&target, size, (1, 1)).is_empty());
    }
}
