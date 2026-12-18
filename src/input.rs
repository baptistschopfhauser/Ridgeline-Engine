use super::{Action, Object, Studio};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    Scale,
    Rotate,
}
impl Tool {
    pub fn hint(self) -> &'static str {
        match self {
            Self::Move => "Move   /   Drag freely or pull an axis",
            Self::Scale => "Scale   /   Drag up to grow or pull an axis",
            Self::Rotate => "Rotate   /   Drag a ring   /   Shift snaps to 15 degrees",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Find,
    Objects,
    Command,
    Wiring,
    Tint,
    Snapshot,
    Name,
    Number(usize),
}
pub struct Drag {
    pub copy: bool,
    pub base: Object,
    pub basis: super::widget::Basis,
    pub last_angle: f64,
    pub swept: f64,
    pub axis: Option<usize>,
    pub x: i32,
    pub y: i32,
    pub pos: [f64; 3],
    pub started: bool,
}
impl Studio {
    pub fn display(field: Option<Field>, text: &str, f: Field, otherwise: &str) -> String {
        if field != Some(f) {
            return otherwise.into();
        }
        let width = if matches!(f, Field::Number(_)) { 8 } else { 21 };
        format!(
            "{}|",
            text.chars()
                .skip(text.chars().count().saturating_sub(width))
                .collect::<String>()
        )
    }
    /// Preserve scene indices for picking, context menus and edits after filtering.
    pub fn object_matches(&self) -> Option<Vec<usize>> {
        let text = self.object_filter.trim();
        if text.is_empty() {
            return None;
        }
        let query = text.to_lowercase();
        let id = query
            .strip_prefix('#')
            .and_then(|id| id.parse::<u32>().ok());
        Some(
            self.scene
                .objects
                .iter()
                .enumerate()
                .filter_map(|(i, o)| {
                    let matches = if let Some(id) = id {
                        o.id == id
                    } else {
                        o.name.to_lowercase().contains(&query)
                    };
                    matches.then_some(i)
                })
                .collect(),
        )
    }
    pub fn type_char(&mut self, c: char) {
        let Some(f) = self.field else { return };
        match c {
            '\u{1b}' => {
                self.field = None;
                if f == Field::Objects {
                    self.object_filter.clear();
                    self.scroll = 0;
                } else if f == Field::Find {
                    self.query.clear()
                }
                return;
            }
            '\u{8}' => {
                self.text.pop();
            }
            '\r' | '\n' => {
                self.field = None;
                if f == Field::Command {
                    if let Some((_, a)) = self.commands().get(self.command_row) {
                        self.act(*a);
                    }
                } else if f == Field::Objects {
                    if let Some(i) = self.object_matches().and_then(|hits| hits.first().copied()) {
                        self.act(Action::Select(i));
                        self.scroll = 0;
                    }
                } else if f != Field::Find {
                    self.act(super::Action::ApplyText(f))
                }
                return;
            }
            _ if !c.is_control() && self.text.len() < if f == Field::Wiring { 512 } else { 96 } => {
                self.text.push(c)
            }
            _ => return,
        }
        self.command_row = 0;
        if f == Field::Objects {
            self.object_filter.clone_from(&self.text);
            self.scroll = 0;
        }
        if f == Field::Find {
            self.query = self.text.clone();
            self.page = 0;
        }
    }
    pub fn apply_text(&mut self, f: Field) -> Result<(), &'static str> {
        let o = self
            .scene
            .objects
            .get_mut(self.sel)
            .ok_or("Select an object")?;
        let s = self.text.trim();
        match f {
            Field::Tint => {
                let hex = s.trim_start_matches('#');
                if hex.len() != 6 {
                    return Err("Use a six digit RGB color");
                };
                o.surface.tint = Some(u32::from_str_radix(hex, 16).map_err(|_| "Expected hex RGB")?)
            }
            Field::Name if !s.is_empty() => o.name = s.into(),
            Field::Number(i) => {
                let x = s
                    .replace(',', ".")
                    .parse::<f64>()
                    .map_err(|_| "Invalid value")?;
                if !x.is_finite() {
                    return Err("Use a finite number");
                }
                match i {
                    0..=2 => o.position[i] = x,
                    3..=5 => o.scale[i - 3] = x,
                    9 => o.rate = x,
                    13..=18 => {
                        let x = x as f32;
                        let range = match i {
                            13 => 0.04..=1.,
                            14 | 15 => 0.0..=1.,
                            16 => 0.0..=64.,
                            17 => 0.0..=10000.,
                            _ => -8.0..=8.,
                        };
                        if !range.contains(&x) {
                            return Err("Outside material range");
                        }
                        self.scene.version = self.scene.version.max(2);
                        let m = o.surface.pbr.get_or_insert_default();
                        match i {
                            13 => m.roughness = x,
                            14 => m.metallic = x,
                            15 => m.ao = x,
                            16 => m.emission = x,
                            17 => m.power = x,
                            _ => self.scene.game.exposure = x,
                        }
                    }
                    12 => {
                        o.parent = match s.parse::<u32>().map_err(|_| "Use a parent ID or 0")? {
                            0 => None,
                            id => Some(id),
                        };
                        self.scene.version = self.scene.version.max(2);
                    }
                    10 | 11 => o.tilt[i - 10] = x.rem_euclid(360.),
                    7 | 8 => o.surface.uv[i - 7] = x as f32,
                    _ => o.rotation = x.rem_euclid(360.),
                }
            }
            _ => (),
        }
        Ok(())
    }
    pub fn begin_drag(&mut self, x: i32, y: i32, axis: Option<usize>) {
        if let Some(o) = self.scene.objects.get(self.sel) {
            if o.surface.locked || o.surface.hidden {
                return;
            }
            self.drag = Some(Drag {
                copy: false,
                x,
                y,
                axis,
                base: o.clone(),
                basis: self.widget.basis,
                swept: 0.,
                last_angle: axis.map_or(0., |i| self.widget.basis.angle(i, [x as f64, y as f64])),
                pos: o.position,
                started: false,
            })
        }
    }
    pub fn shortcut(&mut self, k: u32, shift: bool) -> bool {
        if self.board.open {
            if k == 27 || k == 0xff1b {
                self.act(Action::Board);
            }
            return true;
        }
        if self.field.is_some() || self.inspect.is_some() || self.runtime.is_some() {
            return false;
        }
        let k = self
            .layout
            .keys
            .iter()
            .position(|&x| u32::from(x) == k)
            .map_or_else(
                || if (65..=90).contains(&k) { 0 } else { k },
                |i| u32::from(b"QWER"[i]),
            );
        let a = match k {
            81 => Action::Choose(Tool::Move),
            87 => Action::Choose(Tool::Scale),
            69 => Action::Choose(Tool::Rotate),
            82 => Action::ResetTool,
            37..=40 | 33 | 34 => {
                let horizontal = matches!(k, 37 | 39);
                let axis = if matches!(k, 33 | 34) || shift && !horizontal {
                    2
                } else if horizontal {
                    0
                } else {
                    1
                };
                let sign = if matches!(k, 37 | 40 | 34) { -1. } else { 1. };
                match self.tool {
                    Tool::Move => Action::Edit(axis, if axis == 2 { -sign } else { sign }),
                    Tool::Scale => Action::Edit(axis + 3, sign),
                    Tool::Rotate => Action::Edit(6 + axis, sign),
                }
            }
            _ => return false,
        };
        self.act(a);
        true
    }
    pub fn motion(&mut self, x: i32, y: i32, lift: bool) {
        if self.board.open {
            self.board.motion(x, y);
            return;
        }
        if self.trace_region(x, y) {
            return;
        }
        if self.layout.right_drag {
            self.layout.inspector = self.layout.window.0 - x;
            self.layout.inspector = self.layout.right();
            self.repaint = true;
            return;
        }
        if let Some(horizontal) = self.layout.active {
            if horizontal {
                self.layout.width = x;
            } else {
                self.layout.height = self.layout.window.1 - y;
            }
            (self.layout.width, self.layout.height) = self.layout.size();
            self.repaint = true;
            return;
        }
        let Some(d) = &mut self.drag else { return };
        let dx = (x - d.x) as f64 / self.zoom;
        let dz = (y - d.y) as f64 / self.zoom;
        let (s, c) = self.angle.sin_cos();
        let (p, q) = self.fly.pitch.sin_cos();
        let delta = if lift {
            [0., -dz / q.max(0.15), 0.]
        } else if self.frame.perspective {
            let (width, height) = if self.perf.output == (0, 0) {
                (self.frame.w, self.frame.h)
            } else {
                self.perf.output
            };
            let inv = self.zoom / (1.25 * height as f64);
            let level = d.pos[1] - self.center[1];
            let unproject = |px: i32, py: i32| {
                let u = ((px - self.left) as f64 - width as f64 * 0.5) / self.zoom;
                let v = ((py - self.top) as f64 - height as f64 * 0.5) / self.zoom;
                let f = (v * (1. - p * level * inv) + q * level) / {
                    let d = p + q * v * inv;
                    d.abs().max(0.12).copysign(d)
                };
                let right = u * (1. - (q * f + p * level) * inv);
                [right * c - f * s, right * s + f * c]
            };
            let a = unproject(d.x, d.y);
            let b = unproject(x, y);
            [b[0] - a[0], 0., b[1] - a[1]]
        } else {
            [
                dx * c - dz * s / p.abs().max(0.12).copysign(p),
                0.,
                dx * s + dz * c / 0.6,
            ]
        };
        let mut next = d.base.clone();
        let snap = |v: f64| (v / self.step).round() * self.step;
        let pixels = (x - d.x - y + d.y) as f64;
        let along = d.axis.map_or(pixels / self.zoom, |axis| {
            let [u, v] = d.basis.direction(axis % 3);
            dx * u + dz * v
        });
        match self.tool {
            Tool::Move => {
                if let Some(i) = d.axis {
                    let axes = if self.layout.local_axes {
                        d.base.axes()
                    } else {
                        [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
                    };
                    let mut amount = [0.; 3];
                    if i < 3 {
                        amount[i] = snap(along);
                    } else {
                        let (a, b) = ((i + 1) % 3, (i + 2) % 3);
                        let [u, v] = d.basis.axes[a];
                        let [l, m] = d.basis.axes[b];
                        let det = u * m - v * l;
                        if det.abs() < 0.01 {
                            return;
                        }
                        amount[a] = snap((dx * m - dz * l) / det);
                        amount[b] = snap((dz * u - dx * v) / det);
                    }
                    next.position = std::array::from_fn(|j| {
                        d.pos[j] + (0..3).map(|k| axes[k][j] * amount[k]).sum::<f64>()
                    });
                } else {
                    next.position = std::array::from_fn(|i| d.pos[i] + snap(delta[i]))
                }
            }
            Tool::Scale => {
                if let Some(i) = d.axis {
                    next.scale[i] = (next.scale[i] + snap(along)).clamp(0.01, 10000.)
                } else {
                    let factor = 2f64.powf(pixels / 100.);
                    next.scale = next.scale.map(|v| (v * factor).clamp(0.01, 10000.))
                }
            }
            Tool::Rotate => {
                let angle = match d.axis.unwrap_or(if lift { 0 } else { 1 }) {
                    0 => &mut next.tilt[0],
                    1 => &mut next.rotation,
                    _ => &mut next.tilt[1],
                };
                *angle = (*angle
                    + if let Some(i) = d.axis {
                        let now = d.basis.angle(i, [x as f64, y as f64]);
                        let change = now - d.last_angle;
                        d.swept += change.sin().atan2(change.cos()).to_degrees();
                        d.last_angle = now;
                        let degrees = if lift {
                            (d.swept / 15.).round() * 15.
                        } else {
                            d.swept
                        };
                        if i == 1 { -degrees } else { degrees }
                    } else {
                        pixels
                    })
                .rem_euclid(360.);
            }
        }
        if self.tool != Tool::Move && d.base.surface.pivot.is_some() {
            let before = d.base.pivot_world();
            let after = next.pivot_world();
            for i in 0..3 {
                next.position[i] += before[i] - after[i];
            }
        }
        if next.position.iter().any(|a| a.abs() > 1e9) || self.scene.objects[self.sel] == next {
            return;
        }
        let hierarchy_edit = if !d.copy && self.scene.objects.iter().any(|o| o.parent.is_some()) {
            let original = if d.started {
                self.history.last().unwrap()
            } else {
                &self.scene
            };
            let mut draft = original.clone();
            if self.tool == Tool::Move && self.marked.contains(&d.base.id) {
                move_marked(&mut draft, original, &self.marked, &d.base, &next);
            }
            draft.objects[self.sel] = next.clone();
            if let Err(e) = draft.propagate_edits(original) {
                self.status = e;
                return;
            }
            Some(draft)
        } else {
            None
        };
        if !d.started && d.copy {
            if self.scene.objects.len() >= 2000 {
                return;
            }
            let Some(id) = self
                .scene
                .objects
                .iter()
                .map(|o| o.id)
                .max()
                .unwrap_or(0)
                .checked_add(1)
            else {
                return;
            };
            d.base.id = id;
            next.id = id;
            d.base.name = format!("{} copy", d.base.name.chars().take(40).collect::<String>());
            next.name.clone_from(&d.base.name);
        }
        if !d.started {
            if self.history.len() == 64 {
                self.history.remove(0);
            }
            self.history.push(self.scene.clone());
            self.redo.clear();
            if d.copy {
                self.sel = self.scene.objects.len();
                self.scene.objects.push(d.base.clone());
                self.marked.clear();
            }
            d.started = true;
        }
        if let Some(scene) = hierarchy_edit {
            self.scene = scene;
        } else {
            if !d.copy && self.tool == Tool::Move && self.marked.contains(&d.base.id) {
                move_marked(
                    &mut self.scene,
                    self.history.last().unwrap(),
                    &self.marked,
                    &d.base,
                    &next,
                );
            }
            self.scene.objects[self.sel] = next;
        }
        self.repaint = true;
        self.dirty = true;
        self.levels.pending = true;
        self.status = self.tool.hint().into()
    }
}

fn move_marked(
    scene: &mut super::Scene,
    source: &super::Scene,
    marked: &std::collections::BTreeSet<u32>,
    start: &Object,
    next: &Object,
) {
    let delta: [f64; 3] = std::array::from_fn(|i| next.position[i] - start.position[i]);
    for (o, base) in scene.objects.iter_mut().zip(&source.objects) {
        if marked.contains(&o.id) && !o.surface.locked && !o.surface.hidden {
            o.position = std::array::from_fn(|i| (base.position[i] + delta[i]).clamp(-1e9, 1e9));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openworld_engine::Scene;
    #[test]
    fn shortcuts_keep_play_and_text_separate() {
        let mut a = Studio::new(Scene::default());
        let start = a.scene.objects[0].clone();
        a.shortcut(81, false);
        a.shortcut(38, false);
        a.shortcut(39, false);
        a.shortcut(38, true);
        assert_eq!(a.scene.objects[0].position, [-8.5, 2.5, -10.5]);
        a.shortcut(87, false);
        a.shortcut(39, false);
        assert_eq!(a.scene.objects[0].scale[0], start.scale[0] + 0.5);
        a.shortcut(69, false);
        a.shortcut(39, false);
        assert_eq!(a.scene.objects[0].rotation, 15.);
        a.shortcut(82, false);
        assert_eq!(a.scene.objects[0].rotation, 0.);
        a.act(Action::Undo);
        assert_eq!(a.scene.objects[0].rotation, 15.);
        a.field = Some(Field::Name);
        assert!(!a.shortcut(87, false));
        a.field = None;
        a.act(Action::Play);
        assert!(!a.shortcut(87, false));
        assert!(!a.shortcut(82, false));
    }
    #[test]
    fn handle_drags_form_one_undo_step() {
        let mut a = Studio::new(Scene::default());
        let before = a.scene.clone();
        for tool in [Tool::Move, Tool::Rotate, Tool::Scale] {
            a.act(Action::Choose(tool));
            a.widget.basis = super::super::widget::Basis {
                center: [65., 65.],
                axes: [[1., 0.], [0., -1.], [0., 0.6]],
            };
            a.begin_drag(100, 100, Some(1));
            a.motion(100, 80, false);
            a.motion(100, 60, false);
            assert_ne!(a.scene, before);
            assert_eq!(a.history.len(), 1);
            a.act(Action::Undo);
            assert_eq!(a.scene, before)
        }
    }
}

#[test]
fn nested_drag_reuses_initial_pose() {
    let mut a = Studio::new(super::Scene::default());
    a.scene.version = 3;
    a.scene.objects[1].parent = Some(a.scene.objects[0].id);
    let initial = a.scene.clone();
    a.widget.basis = super::widget::Basis {
        center: [65., 65.],
        axes: [[1., 0.], [0., -1.], [0., 0.6]],
    };
    a.begin_drag(100, 100, Some(1));
    for y in [80, 60, 40] {
        a.motion(100, y, false);
        let delta = |i: usize| a.scene.objects[i].position[1] - initial.objects[i].position[1];
        assert!(delta(0) > 0.);
        assert_eq!(delta(0), delta(1));
    }
    assert_eq!(a.history.len(), 1);
    a.act(Action::Undo);
    assert_eq!(a.scene, initial);
}
