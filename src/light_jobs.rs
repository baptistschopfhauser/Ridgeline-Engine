//! One background export or high-sample bake per editor.
use super::*;
use render::gi::{self, View};
pub enum Output {
    Capture(String),
    Baked(Box<Scene>, bool, u64, gi::Volume),
}
pub type Job = std::thread::JoinHandle<Result<Output, String>>;
impl Studio {
    pub fn start_lighting(&mut self, capture: bool) {
        if self.light_job.is_some() {
            self.status = "Wait for the current lighting task".into();
            return;
        }
        if capture && (!self.frame.perspective || self.perf.output.1 == 0) {
            self.status = "Use the perspective viewport for path tracing".into();
            return;
        }
        let scene = Box::new(self.scene.clone());
        let second = self.second;
        let lib = self.lib.clone();
        let view = View {
            target: self.center,
            yaw: self.angle,
            pitch: self.fly.pitch,
            distance: self.perf.output.1 as f64 * 1.25 / self.zoom,
            ev: self.scene.game.exposure,
        };
        let job = std::thread::Builder::new()
            .name("ridgeline-lighting".into())
            .spawn(move || {
                if capture {
                    let png =
                        gi::World::build(&scene, &lib, true)?.path_png(view, (960, 540), 16)?;
                    let name = format!(
                        "project-data/renders/light-{}.png",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos()
                    );
                    fs::create_dir_all("project-data/renders").map_err(|e| e.to_string())?;
                    recovery::replace(&name, &png).map_err(|e| e.to_string())?;
                    Ok(Output::Capture(name))
                } else {
                    let volume = gi::bake(&scene, &lib)?;
                    Ok(Output::Baked(scene, second, lib.signature, volume))
                }
            });
        match job {
            Ok(j) => {
                self.light_job = Some(j);
                self.status = if capture {
                    "Rendering 960 x 540 / 16 samples per pixel"
                } else {
                    "Baking 144 probes / 192 directions"
                }
                .into();
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    pub fn poll_lighting(&mut self) {
        if !self.light_job.as_ref().is_some_and(|j| j.is_finished()) {
            return;
        }
        let result = self
            .light_job
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err("Lighting task failed".into()));
        self.repaint = true;
        self.status = match result {
            Err(e) => e,
            Ok(Output::Capture(path)) => format!("Saved {path}"),
            Ok(Output::Baked(scene, tab, signature, volume)) => {
                if self.runtime.is_some()
                    || self.drag.is_some()
                    || self.second != tab
                    || self.scene != *scene
                    || self.lib.signature != signature
                {
                    "Scene changed during bake / retry".into()
                } else {
                    let mut next = *scene;
                    next.game.live_gi = false;
                    next.version = 3;
                    next.irradiance = Some(volume);
                    if let Err(e) = next.validate() {
                        self.status = e.to_string();
                        return;
                    }
                    if next != self.scene {
                        if self.history.len() == 64 {
                            self.history.remove(0);
                        }
                        self.history.push(std::mem::replace(&mut self.scene, next));
                        self.redo.clear();
                        self.dirty = true;
                        self.levels.pending = true;
                    }
                    "144 probes baked / Save to keep the result".into()
                }
            }
        }
    }
}

#[test]
fn editor_bake_undo_and_stale_result() {
    let mut a = Studio::new(Scene::default());
    let original = a.scene.clone();
    let wait = |a: &mut Studio| {
        let start = Instant::now();
        while a.light_job.is_some() {
            a.poll_lighting();
            assert!(start.elapsed().as_secs() < 20);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    a.act(Action::BakeGi);
    wait(&mut a);
    assert!(a.scene.irradiance.is_some());
    a.act(Action::Undo);
    assert_eq!(a.scene, original);
    a.act(Action::BakeGi);
    a.act(Action::Hour(Some(17)));
    wait(&mut a);
    assert!(a.scene.irradiance.is_none());
    assert_eq!(a.scene.game.hour, Some(17));
    a.act(Action::LiveGi);
    assert!(a.scene.game.live_gi);
    a.act(Action::GiOff);
    assert!(!a.scene.game.live_gi);
    a.text = "kelvin 3200".into();
    a.act(a.commands()[0].1);
    assert_eq!(a.scene.objects[a.sel].surface.pbr.unwrap().kelvin, 3200);
}
