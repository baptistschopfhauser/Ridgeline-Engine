use super::*;
type Point = (i32, i32);
pub struct Region {
    points: Vec<Point>,
    lasso: bool,
}
impl Region {
    fn vertices(&self) -> Vec<Point> {
        if self.lasso {
            return self.points.clone();
        }
        let (x, y) = self.points[0];
        let (a, b) = *self.points.last().unwrap();
        vec![(x, y), (a, y), (a, b), (x, b)]
    }
    fn spans(&self, mut visit: impl FnMut(i32, i32, i32)) {
        let points = self.vertices();
        let mut edges = Vec::new();
        for y in
            points.iter().map(|p| p.1).min().unwrap()..points.iter().map(|p| p.1).max().unwrap()
        {
            edges.clear();
            for (&(x0, y0), &(x1, y1)) in points.iter().zip(points.iter().cycle().skip(1)) {
                if (y0 > y) != (y1 > y) {
                    let x = x0 as f64
                        + (y as f64 + 0.5 - y0 as f64) * (x1 - x0) as f64 / (y1 - y0) as f64;
                    edges.push((x - 0.5).ceil() as i32);
                }
            }
            edges.sort_unstable();
            for e in edges.as_chunks::<2>().0 {
                visit(y, e[0], e[1]);
            }
        }
    }
    pub fn draw(&self, g: &Canvas) {
        let p = self.vertices();
        for (&(x, y), &(a, b)) in p.iter().zip(p.iter().cycle().skip(1)) {
            let length = (a - x).abs().max((b - y).abs()).max(1);
            for i in (0..length).step_by(3) {
                g.fill(
                    rect(x + (a - x) * i / length, y + (b - y) * i / length, 2, 2),
                    0x51e9dc,
                );
            }
        }
    }
}
impl Studio {
    pub fn pointer_down(&mut self, x: i32, y: i32, ctrl: bool, shift: bool, alt: bool) {
        if self.planet.is_some() {
            self.click(x, y);
            return;
        }
        if self.board.open {
            self.board_down(x, y);
            return;
        }
        let (w, h) = self.perf.output;
        self.region = None;
        if ctrl
            && self.runtime.is_none()
            && self.field.is_none()
            && self.inspect.is_none()
            && self.fly.anchor.is_none()
            && (self.left..self.left + w as i32).contains(&x)
            && (self.top..self.top + h as i32).contains(&y)
            && !self
                .buttons
                .iter()
                .any(|(r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
        {
            self.drag = None;
            self.region = Some(Region {
                points: vec![(x, y)],
                lasso: shift,
            });
            return;
        }
        self.click(x, y);
        if let Some(d) = &mut self.drag {
            d.copy = alt;
        }
    }
    pub fn trace_region(&mut self, x: i32, y: i32) -> bool {
        let Some(r) = &mut self.region else {
            return false;
        };
        let (w, h) = self.perf.output;
        let p = (
            x.clamp(self.left, self.left + w as i32),
            y.clamp(self.top, self.top + h as i32),
        );
        let last = *r.points.last().unwrap();
        if !r.lasso {
            r.points.truncate(1);
            r.points.push(p);
        } else if r.points.len() < 1024 && (p.0 - last.0).abs() + (p.1 - last.1).abs() >= 3 {
            r.points.push(p);
        }
        true
    }
    pub fn finish_region(&mut self, x: i32, y: i32) {
        if self.board.open {
            self.board_up(x, y);
            return;
        }
        self.trace_region(x, y);
        let Some(r) = self.region.take() else { return };
        let mut hits = std::collections::BTreeSet::new();
        let mut sample = |x: i32, y: i32| {
            if let Some(i) = self.perf.pick(
                &self.frame,
                (x - self.left) as usize,
                (y - self.top) as usize,
            ) && let Some(o) = self.scene.objects.get(i)
                && !o.surface.locked
                && !o.surface.hidden
            {
                hits.insert(i);
            }
        };
        let first = r.points[0];
        let click = r
            .points
            .iter()
            .all(|p| (first.0 - p.0).abs() + (first.1 - p.1).abs() < 4);
        if click {
            sample(first.0, first.1);
        } else {
            r.spans(|y, a, b| {
                for x in a..b {
                    sample(x, y);
                }
            });
        }
        if click {
            if let Some(i) = hits.first() {
                let id = self.scene.objects[*i].id;
                if !self.marked.remove(&id) {
                    self.marked.insert(id);
                    self.sel = *i;
                } else if let Some(idx) = self
                    .scene
                    .objects
                    .iter()
                    .position(|o| self.marked.contains(&o.id))
                {
                    self.sel = idx;
                }
            }
        } else {
            self.marked = hits.iter().map(|i| self.scene.objects[*i].id).collect();
            if let Some(i) = hits.first() {
                self.sel = *i;
            }
        }
        self.repaint = true;
        self.status = format!("{} marked", self.marked.len());
    }
}

#[test]
fn marquee_lasso_and_collections() {
    use Action::*;
    let mut a = Studio::new(Scene::default());
    a.left = 0;
    a.top = 0;
    a.frame.w = 4;
    a.frame.h = 4;
    a.frame.ids = vec![1, 1, 0, 2, 1, 0, 0, 2, 0, 0, 0, 0, 3, 3, 3, 3];
    a.perf.output = (80, 80);
    a.scene.objects[2].surface.locked = true;
    a.pointer_down(0, 0, true, false, false);
    a.finish_region(80, 80);
    assert_eq!(a.marked.len(), 2);
    a.act(SaveGroup(7));
    a.act(SetLayer(3));
    a.text = "collect Skyline".into();
    a.act(Collect);
    a.act(ToggleLayer(3));
    assert!(a.scene.objects[0].surface.hidden);
    a.act(Undo);
    let json = serde_json::to_vec(&a.scene).unwrap();
    let saved: Scene = serde_json::from_slice(&json).unwrap();
    saved.validate().unwrap();
    assert_eq!(saved.objects[0].surface.collection, "Skyline");
    assert_eq!(saved.objects[2].surface.groups, 0);
    a.act(ClearMarks);
    a.act(RecallGroup(7));
    assert_eq!(a.marked.len(), 2);
    a.pointer_down(0, 0, true, true, false);
    a.motion(55, 0, false);
    a.motion(0, 55, false);
    a.finish_region(0, 0);
    assert_eq!(a.marked.len(), 1);
    assert!(a.marked.contains(&1));
    a.text = "skyline".into();
    let action = a.commands()[0].1;
    a.act(action);
    assert_eq!(a.marked.len(), 2);
    a.act(ClearMarks);
    a.act(RecallLayer(3));
    assert_eq!(a.marked.len(), 2);
}
#[test]
fn alt_drag_and_group_move() {
    let mut a = Studio::new(Scene::default());
    a.left = 0;
    a.top = 0;
    a.perf.output = (400, 300);
    a.frame.w = 1;
    a.frame.h = 1;
    a.frame.ids = vec![1];
    a.act(Action::Choose(Tool::Move));
    let original = a.scene.clone();
    a.pointer_down(100, 100, false, false, true);
    assert_eq!(a.scene, original);
    a.motion(175, 100, false);
    a.motion(230, 110, false);
    assert_eq!(a.scene.objects.len(), 4);
    assert_eq!(a.history.len(), 1);
    assert_eq!(a.scene.objects[0], original.objects[0]);
    a.scene.validate().unwrap();
    a.act(Action::Undo);
    assert_eq!(a.scene, original);
    a.marked.extend([1, 2]);
    a.pointer_down(100, 100, false, false, false);
    a.motion(175, 100, false);
    assert_ne!(a.scene.objects[1], original.objects[1]);
    assert_eq!(a.scene.objects[2], original.objects[2]);
    a.act(Action::Undo);
    assert_eq!(a.scene, original);
}

#[test]
fn planes_local_and_pinned_pivot() {
    let mut a = Studio::new(Scene::default());
    a.zoom = 10.;
    a.scene.objects[0].rotation = 90.;
    a.widget.basis = widget::Basis {
        center: [40., 40.],
        axes: [[1., 0.], [0., -1.], [0.5, 0.5]],
    };
    let original = a.scene.objects[0].position;
    a.act(Action::Choose(Tool::Move));
    a.begin_drag(40, 40, Some(5));
    a.motion(60, 30, false);
    assert_eq!(
        a.scene.objects[0].position,
        [original[0] + 2., original[1] + 1., original[2]]
    );
    a.act(Action::Undo);
    a.layout.local_axes = true;
    a.begin_drag(40, 40, Some(0));
    a.motion(60, 40, false);
    assert!((a.scene.objects[0].position[2] - original[2] - 2.).abs() < 1e-8);
    a.text = "pivot 0 -0.5 0".into();
    assert!(matches!(a.commands()[0].1, Action::Pivot));
    a.act(Action::Pivot);
    let pivot = a.scene.objects[0].pivot_world();
    a.act(Action::Choose(Tool::Scale));
    a.begin_drag(40, 40, Some(1));
    a.motion(40, 20, false);
    assert_eq!(a.scene.objects[0].pivot_world(), pivot);
}
