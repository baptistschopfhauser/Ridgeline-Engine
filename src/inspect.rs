use super::*;
pub const SIZE: usize = 300;
pub struct Inspect {
    pub index: usize,
    pub angle: f32,
    pub zoom: f32,
    pub pixels: Vec<u32>,
}
impl Inspect {
    fn update(&mut self, lib: &Library) {
        self.pixels = render::inspect(&lib.items[self.index].data, SIZE, self.angle, self.zoom)
    }
}
impl Studio {
    pub fn context(&mut self, x: i32, y: i32) {
        if self.runtime.is_some() {
            return;
        }
        let action = self
            .buttons
            .iter()
            .find(|(r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
            .map(|(_, a)| *a);
        self.field = None;
        self.drag = None;
        if matches!(action, Some(Action::InsetPick)) {
            self.inset_center[0] += (x - self.left - 128) as f64 / self.inset_zoom;
            self.inset_center[2] += (y - self.top - 110) as f64 / self.inset_zoom;
            self.repaint = true;
            return;
        }
        if let Some(Action::Select(i)) = action
            && i < self.scene.objects.len()
        {
            self.inspect = None;
            self.act(Action::Select(i));
            self.open_commands();
            self.text = "Object actions".into();
            self.command_row = 0;
        } else if let Some(Action::Use(i)) = action {
            self.inspect_asset(i);
        } else {
            self.inspect = None;
        }
    }
    pub fn inspect_asset(&mut self, i: usize) {
        if self.lib.items.get(i).is_some() {
            let mut preview = Inspect {
                index: i,
                angle: 0.64,
                zoom: 1.,
                pixels: vec![],
            };
            preview.update(&self.lib);
            self.inspect = Some(preview);
        } else {
            self.inspect = None
        }
    }
    pub fn change_preview(&mut self, angle: f32, zoom: f32) {
        if let Some(p) = &mut self.inspect {
            p.angle += angle;
            p.zoom = (p.zoom * zoom).clamp(0.5, 4.);
            p.update(&self.lib)
        }
    }
    pub fn focus_usage(&mut self, i: usize) {
        let Some(item) = self.lib.items.get(i) else {
            return;
        };
        let len = self.scene.objects.len();
        for j in 1..=len {
            let idx = (self.sel + j) % len;
            let o = &self.scene.objects[idx];
            if o.asset.as_ref() == Some(&item.id)
                || o.texture.as_ref() == Some(&item.id)
                || o.surface.normal.as_ref() == Some(&item.id)
            {
                self.sel = idx;
                self.scroll = idx.saturating_sub(2);
                self.center = o.position;
                self.repaint = true;
                self.status = format!("Used by {}", o.name);
                return;
            }
        }
        self.status = "No objects use this asset".into()
    }
}

#[test]
fn outliner_context_targets_clicked_row() {
    let mut a = Studio::new(Scene::default());
    a.buttons.push((rect(10, 100, 150, 30), Action::Select(2)));
    a.context(15, 110);
    assert_eq!(a.sel, 2);
    assert_eq!(a.commands().len(), 8);
    a.command_row = 2;
    a.type_char('\r');
    assert!(a.scene.objects[2].surface.locked);
    assert!(!a.scene.objects[0].surface.locked);
}

#[test]
fn separate_top_view_navigation() {
    let mut a = Studio::new(Scene::default());
    let start = (a.center, a.zoom);
    a.act(Action::Inset);
    a.buttons
        .push((rect(a.left + 12, a.top + 38, 232, 144), Action::InsetPick));
    let k = a.inset_zoom;
    a.pointer = (a.left + 168, a.top + 120);
    a.wheel(a.pointer.0, true);
    assert!(a.inset_zoom > k);
    a.right_press(a.pointer.0, a.pointer.1);
    assert!((a.inset_center[0] - start.0[0] - 40. / k).abs() < 1e-8);
    assert!((a.inset_center[2] - start.0[2] - 10. / k).abs() < 1e-8);
    assert_eq!((a.center, a.zoom), start);
}
