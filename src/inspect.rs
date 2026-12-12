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
        if let Some(Action::Use(i)) = action {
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
