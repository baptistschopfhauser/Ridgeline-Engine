use super::*;
use Action::*;
use symbols::Icon;
const BASE: u32 = 0x0b1019;
const PANEL: u32 = 0x151d2a;
const TILE: u32 = 0x243144;
const LINE: u32 = 0x303f54;
const TEXT: u32 = 0xe6edf8;
const DIM: u32 = 0xa3b3cb;
const ACCENT: u32 = 0x67e6cb;
const ON: u32 = 0x173f43;
const HOVER: u32 = 0x33465f;
const WELL: u32 = 0x0e1521;
fn short(t: &str, n: usize) -> String {
    if t.chars().count() > n {
        format!(
            "{}..",
            t.chars().take(n.saturating_sub(2)).collect::<String>()
        )
    } else {
        t.into()
    }
}
impl Canvas {
    fn fit(&self, t: &str, width: i32) -> String {
        if self.measure(t) <= width {
            return t.into();
        }
        let mut s = String::new();
        let limit = width - self.measure("...");
        for c in t.chars() {
            s.push(c);
            if self.measure(&s) > limit {
                s.pop();
                break;
            }
        }
        s + "..."
    }
    pub(super) fn text(&self, x: i32, y: i32, color: u32, t: &str) {
        self.ink(color);
        self.label(x, y, t)
    }
    pub(super) fn block(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if w > 0 && h > 0 {
            self.fill(rect(x, y, w, h), c)
        }
    }
}
impl Studio {
    pub fn draw(&mut self, g: Canvas, w: i32, h: i32) {
        self.poll();
        self.buttons.clear();
        self.count += 1;
        let dt = self.since.elapsed().as_secs_f32();
        if dt >= 0.5 {
            self.fps = self.count as f32 / dt;
            self.since = Instant::now();
            self.count = 0
        }
        if self.runtime.is_none() && (self.planet.is_none() || w < 500 || h < 280) {
            g.block(0, 0, w, h, BASE);
        }
        if w < 32 || h < 32 {
            return;
        }
        if let Some(planet) = &mut self.planet {
            planet.draw(&g, w, h, self.pointer);
            return;
        }
        if self.board.open {
            self.draw_board(&g, w, h);
            return;
        }
        self.log_status();
        let play = self.runtime.is_some();
        if !play && (w < 920 || h < 580) {
            g.text(20, 25, TEXT, "Enlarge the window to at least 920 x 580");
            return;
        }
        let immersive = self.immersive && !play;
        self.layout.window = (w, h);
        let (sidebar, tray) = self.layout.size();
        let left = if play || immersive { 0 } else { sidebar };
        let r = if play || immersive {
            w
        } else {
            w - self.layout.right()
        };
        let bottom = if play || immersive {
            h
        } else if self.browser {
            h - tray
        } else {
            h - 30
        };
        let top = if self.standalone || immersive {
            0
        } else if play {
            52
        } else {
            94
        };
        self.left = left;
        self.top = top;
        let dim = (
            (r - left).clamp(1, 7680) as usize,
            (bottom - top).clamp(1, 4320) as usize,
        );
        if !play {
            self.keep_above_ground(dim.1);
        }
        let render_size = self.perf.size(dim);
        let refresh_inset = self.repaint || dim != self.perf.output;
        if self.stats
            || self.runtime.as_ref().is_some_and(|rt| !rt.paused)
            || self.repaint
            || dim != self.perf.output
            || render_size != (self.frame.w, self.frame.h)
        {
            let start = Instant::now();
            let mut pose = None;
            let mut street_pitch = None;
            let mut view = if let Some(rt) = &self.runtime {
                let (pos, angle) = rt.display_pose(self.acc / openworld_engine::STEP);
                let zoom = if rt.car.is_none()
                    && let Some([pitch, distance]) = rt.scene().game.lens
                {
                    street_pitch = Some(pitch);
                    dim.1 as f64 * 1.25 / distance * (self.play_zoom / 24.)
                } else if rt.car.is_some() {
                    pose = Some((pos, angle));
                    self.play_zoom.clamp(17., 48.)
                } else {
                    self.play_zoom
                };
                if let Some(r) = rt.street() {
                    let (target, yaw, pitch, distance) =
                        r.camera(rt.car.as_ref().unwrap(), rt.scene());
                    street_pitch = Some(pitch);
                    (target, yaw, dim.1 as f64 * 1.25 / distance)
                } else if rt.scene().game.bay && rt.car.is_some() {
                    let (sn, cs) = angle.sin_cos();
                    (
                        [pos[0] + sn * 2.25, 1.55, pos[2] - cs * 2.25],
                        angle,
                        dim.1 as f64 * 1.25 / 12.,
                    )
                } else {
                    (pos, angle, zoom)
                }
            } else {
                (self.center, self.angle, self.zoom)
            };
            view.2 *= render_size.1 as f64 / dim.1 as f64;
            self.render_ms = self
                .frame
                .render(viewport::Snapshot {
                    size: render_size,
                    scene: self.runtime.as_ref().map_or(&self.scene, |rt| rt.scene()),
                    assets: &self.lib,
                    camera: viewport::Camera {
                        target: view.0,
                        yaw: view.1,
                        zoom: view.2,
                        pitch: if street_pitch.is_some() {
                            street_pitch
                        } else if play && pose.is_some() && self.scene.game.bay {
                            Some(0.185)
                        } else {
                            (!play).then_some(self.fly.pitch)
                        },
                        perspective: self.frame.perspective,
                    },
                    selected: (!play).then_some(self.sel),
                    drive: self.runtime.as_ref().and_then(|rt| rt.car.as_ref()),
                    pose,
                })
                .as_secs_f32()
                * 1000.;
            self.perf.update(&self.frame, dim);
            self.ms = start.elapsed().as_secs_f32() * 1000.;
            self.perf.record(self.ms);
            self.repaint = self.frame.gi.pending()
                || self.inset.as_ref().is_some_and(|f| {
                    f.gi.pending()
                        && !play
                        && !immersive
                        && self.inspect.is_none()
                        && dim.0 >= 420
                        && dim.1 >= 250
                });
        }
        self.frame.present(&self.perf.presentation, &g, left, top);
        self.widget_image(&g);
        if let Some(r) = &self.region {
            r.draw(&g);
        }
        if self.frame.shadow_overflow && !self.standalone {
            g.soft(left + 12, bottom - 72, 300, 26, BASE);
            g.text(
                left + 20,
                bottom - 68,
                ACCENT,
                "Sun shadow budget exceeded / contacts",
            );
        }
        if !play
            && !immersive
            && self.inspect.is_none()
            && dim.0 >= 420
            && dim.1 >= 250
            && let Some(f) = &mut self.inset
        {
            let x = left + 12;
            let y = top + 38;
            if refresh_inset || f.w == 0 {
                f.perspective = false;
                f.pitch = Some(1.569);
                f.scene(
                    (232, 144),
                    &self.scene,
                    &self.lib,
                    (self.inset_center, 0., self.inset_zoom),
                    Some(self.sel),
                    None,
                );
            }
            g.block(x - 2, y - 26, 236, 172, BASE);
            g.text(x + 6, y - 22, ACCENT, "TOP   RMB pan / Wheel zoom");
            g.text(x + 210, y - 22, TEXT, "X");
            let mut target = viewport::Presentation::default();
            f.prepare(&mut target, (232, 144));
            f.present(&target, &g, x, y);
            self.buttons.push((rect(x, y - 26, 232, 26), Inset));
            self.buttons.push((rect(x, y, 232, 144), InsetPick));
        }
        if immersive {
            g.soft(12, 12, 190, 27, BASE);
            g.text(22, 17, ACCENT, "F11   Restore workspace");
            self.buttons.push((rect(12, 12, 190, 27), Immersive));
            if self.stats {
                g.text(
                    220,
                    17,
                    TEXT,
                    &format!("{:.0} FPS     {:.2} ms", self.fps, self.ms),
                );
            }
            return;
        }
        if let Some(rt) = &self.runtime
            && let Some(r) = rt.street()
        {
            if !r.hud && self.standalone && !rt.paused {
                return;
            }
            let car = rt.car.as_ref().unwrap();
            let y = if self.standalone { 20 } else { 65 };
            let mint = 0x63ffe1;
            let dark = 0x101829;
            let gold = 0xffce68;
            let [tx, tz] = r.target();
            let [x, _, z] = r.pos;
            let dist = (tx - x).hypot(tz - z);
            let angle = (tx - x).atan2(z - tz) - r.yaw;
            let dir = if angle.cos() < -0.65 {
                "BEHIND"
            } else if angle.sin() > 0.2 {
                "RIGHT"
            } else if angle.sin() < -0.2 {
                "LEFT"
            } else {
                "AHEAD"
            };
            g.soft(18, y, 290, 98, dark);
            g.block(18, y, 4, 98, mint);
            g.text(34, y + 10, mint, "NEON COURIER    /    MERIDIAN BAY");
            g.text(
                34,
                y + 36,
                TEXT,
                &format!(
                    "{}   /   {:.0} m   {}",
                    if r.stop == 0 {
                        "Collect parcel"
                    } else {
                        "Delivery on foot"
                    },
                    dist,
                    dir
                ),
            );
            g.text(
                34,
                y + 64,
                gold,
                &format!(
                    "$ {}     {} deliveries    {:02}:{:02}",
                    r.stop.saturating_sub(1) * 250,
                    r.stop.saturating_sub(1),
                    r.clock as u32 / 60,
                    r.clock as u32 % 60
                ),
            );
            if w > 560 {
                let mx = w - 100;
                let my = y + 77;
                g.soft(mx - 77, my - 77, 154, 154, dark);
                let map_scale = if r.driving { 1. } else { 3. };
                for j in -2..=2 {
                    let dx = (((x / 64.).round() * 64. + j as f64 * 64. - x) * map_scale) as i32;
                    let dz = (((z / 64.).round() * 64. + j as f64 * 64. - z) * map_scale) as i32;
                    if dx.abs() < 69 {
                        g.block(mx + dx - 5, my - 72, 10, 144, 0x35435b);
                    }
                    if dz.abs() < 69 {
                        g.block(mx - 72, my + dz - 5, 144, 10, 0x35435b);
                    }
                }
                for (a, b, col) in [(tx, tz, mint), (car.position[0], car.position[2], 0xff7048)] {
                    let k = 67. / (a - x).abs().max((b - z).abs()).max(67. / map_scale);
                    g.block(
                        mx + ((a - x) * k) as i32 - 4,
                        my + ((b - z) * k) as i32 - 4,
                        9,
                        9,
                        col,
                    );
                }
                g.block(mx - 3, my - 3, 7, 7, TEXT);
                g.block(
                    mx + (r.yaw.sin() * 10.) as i32 - 2,
                    my - (r.yaw.cos() * 10.) as i32 - 2,
                    5,
                    5,
                    gold,
                );
                g.text(mx - 71, my + 81, TEXT, "NORTH UP   /   CITY");
            }
            let prompt = if rt.paused {
                "Paused   /   Space to resume"
            } else if r.ttl > 0. {
                r.message
            } else if r.driving {
                "F   Exit when stopped"
            } else if r.distance(car) < 3.6 {
                "F   Enter coupe"
            } else {
                "Reach the mint beacon on foot"
            };
            let width = 344.min(w);
            g.soft((w - width) / 2, h - 99, width, 32, dark);
            g.text((w - width) / 2 + 15, h - 92, mint, prompt);
            g.soft(16, h - 49, (w - 32).max(1), 33, dark);
            let text = if r.driving {
                format!(
                    "{:03.0} km/h    WASD Drive    Shift Boost    E Drift    RMB Look    C Center    Space Pause    Esc Exit",
                    car.speed.abs() * 3.6
                )
            } else {
                "WASD Move    Shift Sprint    J Jump    F Car    RMB Look    Wheel Zoom    Q/E Orbit    C Center    H HUD    Space Pause    Esc Exit".into()
            };
            g.text(29, h - 42, TEXT, &text);
            if self.standalone {
                return;
            }
        } else if let Some(rt) = &self.runtime
            && let Some(car) = &rt.car
            && let Some(run) = &car.run
        {
            let top = if self.standalone { 18 } else { 62 };
            let mint = 0x65ffe1;
            let dark = 0x101827;
            let gold = 0xffce68;
            let clock = |s: f64| format!("{:02}:{:05.2}", s as u32 / 60, s % 60.);
            let [tx, tz] = run.target();
            let [x, _, z] = car.position;
            let angle = (tx - x).atan2(z - tz) - car.yaw;
            let direction = if angle.cos() < -0.55 {
                "U-TURN"
            } else if angle.sin() > 0.26 {
                "RIGHT  >"
            } else if angle.sin() < -0.26 {
                "<  LEFT"
            } else {
                "AHEAD"
            };
            if w >= 540 && h >= 330 {
                g.soft(18, top, 268, 98, dark);
                g.block(18, top, 4, 98, mint);
                g.text(33, top + 10, mint, "MERIDIAN BAY    /    SUNSET RUN");
                g.text(
                    33,
                    top + 34,
                    TEXT,
                    &format!(
                        "LAP {:02}    {}    Gate {:02} / 12",
                        run.laps + 1,
                        clock(run.elapsed),
                        run.gate + 1
                    ),
                );
                g.text(
                    33,
                    top + 56,
                    gold,
                    &format!(
                        "{}   {:.0} m     {}",
                        direction,
                        run.distance(car.position),
                        if run.flash > 0. { "CLEAR" } else { "" }
                    ),
                );
                g.text(
                    33,
                    top + 77,
                    DIM,
                    &format!(
                        "BEST   {}     Penalty +{:.0}s",
                        run.best.map_or("--:--.--".into(), clock),
                        run.penalty
                    ),
                );
                let (mx, my) = (w - 189, top);
                g.soft(mx, my, 171, 171, dark);
                for j in -2..=2 {
                    let dx = (32. - (x + 32.).rem_euclid(64.)) * 0.54;
                    let dz = (32. - (z + 32.).rem_euclid(64.)) * 0.54;
                    let px = 85 + j * 35 + dx as i32;
                    let py = 85 + j * 35 + dz as i32;
                    if (5..166).contains(&px) {
                        g.block(mx + px - 3, my + 5, 6, 161, 0x35405a);
                    }
                    if (5..166).contains(&py) {
                        g.block(mx + 5, my + py - 3, 161, 6, 0x35405a);
                    }
                }
                for (i, [a, b]) in openworld_engine::bay::ROUTE.iter().enumerate() {
                    let dx = (a - x) * 0.54;
                    let dz = (b - z) * 0.54;
                    if i != run.gate && dx.abs().max(dz.abs()) < 78. {
                        g.block(mx + 83 + dx as i32, my + 83 + dz as i32, 4, 4, 0xa595d9);
                    }
                }
                let scale = 0.54_f64.min(77. / (tx - x).abs().max((tz - z).abs()).max(1.));
                g.soft(
                    mx + 80 + ((tx - x) * scale) as i32,
                    my + 80 + ((tz - z) * scale) as i32,
                    11,
                    11,
                    mint,
                );
                g.soft(mx + 80, my + 80, 11, 11, 0xff6532);
                g.block(
                    mx + 83 + (car.yaw.sin() * 9.) as i32,
                    my + 83 - (car.yaw.cos() * 9.) as i32,
                    5,
                    5,
                    TEXT,
                );
                g.soft(18, h - 91, 250, 69, dark);
                g.text(
                    32,
                    h - 82,
                    TEXT,
                    &format!(
                        "{:03.0} KM/H    {}    {}",
                        car.speed.abs() * 3.6,
                        if car.speed < 0. { "REV" } else { "DRIVE" },
                        if run.slide {
                            "SLIDE"
                        } else if run.thrust {
                            "BOOST"
                        } else {
                            ""
                        }
                    ),
                );
                g.block(32, h - 57, 220, 7, 0x374360);
                g.block(32, h - 57, (220. * run.boost) as i32, 7, mint);
                g.text(32, h - 45, DIM, "SHIFT   Boost      E   Handbrake");
                if w > 890 && run.running && !rt.paused {
                    g.soft(w - 464, h - 53, 446, 31, dark);
                    g.text(
                        w - 451,
                        h - 47,
                        TEXT,
                        "WASD   Drive    C   Recover    R   Restart    Space   Pause    Esc   Exit",
                    );
                }
                if rt.paused || !run.running {
                    g.soft(w / 2 - 145, h - 62, 290, 38, dark);
                    g.text(
                        w / 2 - 124,
                        h - 52,
                        mint,
                        if rt.paused {
                            "PAUSED    /    Space to resume"
                        } else {
                            "W   Start the clock   /   Explore freely"
                        },
                    );
                }
            }
            if self.standalone {
                return;
            }
        }
        if self.standalone {
            g.block(20, 82, 210, 26, BASE);
            g.text(
                30,
                87,
                ACCENT,
                if self.frame.gpu_active() {
                    "F8   GPU / Direct3D 11"
                } else if self.frame.backend_error.is_some() {
                    "F8   CPU fallback"
                } else {
                    "F8   CPU renderer"
                },
            );
            let rt = self.runtime.as_ref().unwrap();
            g.block(20, 20, 410, 58, BASE);
            g.text(32, 27, ACCENT, &rt.hud());
            g.text(
                32,
                50,
                TEXT,
                "WASD   Move     Space   Pause     R   Restart     Esc   Exit",
            );
            return;
        }
        let matches = self.object_matches();
        let count = matches.as_ref().map_or(self.scene.objects.len(), Vec::len);
        let other = self.other_dirty();
        let mut button = |x: i32, y: i32, width: i32, t: &str, a: Action, active: bool| {
            let b = rect(x, y, width, 27);
            let hover =
                (x..x + width).contains(&self.pointer.0) && (y..y + 27).contains(&self.pointer.1);
            let row = matches!(a, Select(_));
            let tab = matches!(
                a,
                MaterialTab(_)
                    | GameTab
                    | Filter(_)
                    | ToggleBrowser
                    | Levels
                    | Dock(_)
                    | SceneTab(_)
            );
            let field = matches!(a, Field(_));
            let flat = row
                || tab
                || matches!(
                    a,
                    Stats
                        | Undo
                        | Redo
                        | ResetTool
                        | Build
                        | Save
                        | Add
                        | RendererSwitch
                        | Choose(_)
                );
            let bg = if matches!(a, Play) {
                if play {
                    0xff9184
                } else if hover {
                    0x9dffe5
                } else {
                    ACCENT
                }
            } else if hover {
                HOVER
            } else if active {
                ON
            } else if field {
                WELL
            } else if flat {
                PANEL
            } else {
                TILE
            };
            let ink = if matches!(a, Play) {
                BASE
            } else if active {
                ACCENT
            } else if matches!(a, Delete) {
                0xff918d
            } else if matches!(a, Planet) {
                0xafcaff
            } else if flat && !hover && !row {
                DIM
            } else {
                TEXT
            };
            if bg != PANEL {
                g.soft(x, y, width, 27, bg);
            }
            if active && tab {
                g.block(x + 7, y + 25, width - 14, 2, ACCENT)
            }
            if field {
                g.block(
                    x + 4,
                    y + 26,
                    width - 8,
                    1,
                    if active { ACCENT } else { LINE },
                );
            }
            if let Choose(tool) = a {
                let key = (self.layout.keys[tool as usize] as char).to_string();
                let glyph = match tool {
                    Tool::Move => Icon::Move,
                    Tool::Rotate => Icon::Rotate,
                    Tool::Scale => Icon::Scale,
                };
                g.icon(x + 6, y + 5, glyph, ink, bg);
                g.text(x + 26, y + 5, ink, t);
                g.soft(
                    x + width - 24,
                    y + 4,
                    19,
                    19,
                    if active { ACCENT } else { TILE },
                );
                g.text(
                    x + width - 15 - g.measure(&key) / 2,
                    y + 5,
                    if active { BASE } else { DIM },
                    &key,
                );
            } else if let Select(i) = a {
                let o = &self.scene.objects[i];
                let (glyph, hue) = match t {
                    "H" => (Icon::Hidden, DIM),
                    "L" => (Icon::Lock, 0xf6be79),
                    "*" => (Icon::Star, ACCENT),
                    "M" => (Icon::Cube, 0x88beff),
                    "+" => (Icon::Diamond, 0xffcb76),
                    "~" => (Icon::Hover, 0xb4a1f9),
                    "@" => (Icon::Spin, 0xae9aff),
                    _ => (Icon::Cube, 0x91a3bc),
                };
                if active {
                    g.block(x, y + 5, 3, 17, ACCENT)
                }
                let pad = if o.parent.is_some() { 20 } else { 8 };
                if o.parent.is_some() {
                    g.block(x + 9, y, 1, 14, LINE);
                    g.block(x + 9, y + 13, 7, 1, LINE)
                }
                g.icon(x + pad, y + 5, glyph, hue, bg);
                let name = g.fit(
                    &o.name,
                    width - pad - if o.surface.layer == 0 { 29 } else { 50 },
                );
                g.text(
                    x + pad + 23,
                    y + 5,
                    if o.surface.hidden { DIM } else { ink },
                    &name,
                );
                if o.surface.layer != 0 {
                    g.text(
                        x + width - 20,
                        y + 5,
                        if active { ACCENT } else { 0x8294ae },
                        &(u16::from(o.surface.layer) + 1).to_string(),
                    );
                }
            } else {
                let glyph = match a {
                    Play if !play => Some(Icon::Play),
                    Save => Some(Icon::Save),
                    Add => Some(Icon::Plus),
                    Build => Some(Icon::Build),
                    Undo => Some(Icon::Undo),
                    Redo => Some(Icon::Redo),
                    Stats => Some(Icon::Stats),
                    ToggleBrowser => Some(Icon::Folder),
                    Planet => Some(Icon::Planet),
                    Field(input::Field::Find | input::Field::Objects | input::Field::Command) => {
                        Some(Icon::Search)
                    }
                    Dock(4) => Some(Icon::Light),
                    _ => None,
                };
                let space = if glyph.is_some() && !t.is_empty() {
                    21
                } else if glyph.is_some() {
                    16
                } else {
                    0
                };
                let label = g.fit(t, width - space - if field { 12 } else { 6 });
                let pad = if field {
                    8
                } else {
                    ((width - g.measure(&label) - space) / 2).max(3)
                };
                if let Some(icon) = glyph {
                    g.icon(x + pad, y + 5, icon, ink, bg);
                }
                if !label.is_empty() {
                    g.text(x + pad + space, y + 5, ink, &label)
                }
            }
            self.buttons.push((b, a))
        };
        g.block(0, 0, w, 50, PANEL);
        g.icon(13, 9, Icon::Ridge, ACCENT, PANEL);
        g.strong(52, 15, TEXT, "Ridgeline");
        g.block(135, 12, 1, 26, LINE);
        button(
            148,
            12,
            83,
            if play { "Stop  F5" } else { "Play  F5" },
            Play,
            true,
        );
        if let Some(rt) = &self.runtime {
            button(
                243,
                12,
                78,
                if rt.paused { "Resume" } else { "Pause" },
                Pause,
                rt.paused,
            );
            button(329, 12, 77, "Restart", Restart, false);
            if rt.paused {
                button(414, 12, 63, "Step", Advance, false)
            }
            g.text(491, 17, TEXT, &g.fit(&rt.hud(), w - 720));
        } else {
            button(239, 12, 64, "Cube", Add, false);
            button(305, 12, 31, "", Undo, false);
            button(337, 12, 31, "", Redo, false);
            g.block(376, 16, 1, 18, LINE);
            button(
                384,
                12,
                74,
                if self.dirty { "Save *" } else { "Save" },
                Save,
                false,
            );
            button(460, 12, 67, "Build", Build, false);
            g.block(534, 16, 1, 18, LINE);
            button(
                541,
                12,
                91,
                "Content",
                ToggleBrowser,
                self.browser && !self.levels.show && self.layout.dock == 0,
            );
            button(
                636,
                12,
                59,
                "Levels",
                Levels,
                self.levels.show && self.browser,
            );
            let wide = w >= 1080;
            let x = if wide {
                let (a, b) = if self.second {
                    (other, self.dirty)
                } else {
                    (self.dirty, other)
                };
                button(
                    707,
                    12,
                    73,
                    if a { "Scene A *" } else { "Scene A" },
                    SceneTab(false),
                    !self.second,
                );
                button(
                    784,
                    12,
                    73,
                    if b { "Scene B *" } else { "Scene B" },
                    SceneTab(true),
                    self.second,
                );
                870
            } else {
                button(
                    700,
                    12,
                    51,
                    if self.second { "B > A" } else { "A > B" },
                    SceneTab(!self.second),
                    other,
                );
                757
            };
            let width = if w >= 975 { 88 } else { 32 };
            button(
                x,
                12,
                width,
                if width == 32 { "" } else { "Planet" },
                Planet,
                false,
            );
            if w >= 1198 {
                button(
                    x + width + 12,
                    12,
                    (w - 1157).min(191),
                    if w >= 1320 {
                        "Commands   Ctrl+P"
                    } else if w >= 1239 {
                        "Ctrl+P"
                    } else {
                        ""
                    },
                    Field(input::Field::Command),
                    false,
                );
            }
        }
        let edge = if w >= 1146 { w - 85 } else { w - 43 };
        if cfg!(windows) && w >= 920 {
            let width = if w >= 1146 { 90 } else { 70 };
            button(
                edge - width - 6,
                12,
                width,
                if self.frame.gpu_active() {
                    "GPU   F8"
                } else if self.frame.backend_error.is_some() {
                    "CPU !  F8"
                } else {
                    "CPU   F8"
                },
                RendererSwitch,
                self.frame.gpu_active(),
            );
        }
        button(
            edge,
            12,
            w - edge - 9,
            if w >= 1146 { "Stats" } else { "" },
            Stats,
            self.stats,
        );
        if !play {
            let flying = self.fly.anchor.is_some();
            let x = left + 130;
            let msg = if flying {
                format!(
                    "FLY   {:.1} m/s   |   WASD   Q/E   Shift   Scroll",
                    self.fly.speed
                )
            } else if r - left > 650 {
                "RMB   Fly     F   Focus     Ctrl + 1-3   Save view     1-3   Recall".into()
            } else {
                "RMB   Fly     F   Focus".into()
            };
            let msg = g.fit(&msg, r - x - 22);
            g.soft(x, bottom - 39, g.measure(&msg) + 16, 27, BASE);
            g.text(x + 7, bottom - 34, if flying { ACCENT } else { DIM }, &msg);
        }
        if !play {
            button(
                left + 12,
                bottom - 39,
                108,
                if self.frame.perspective {
                    "Perspective"
                } else {
                    "Orthographic"
                },
                Perspective,
                self.frame.perspective,
            );
        }
        if !play {
            g.block(left, 52, r - left, 41, PANEL);
            g.block(left, 92, r - left, 2, BASE);
            for (i, (tool, label)) in [
                (Tool::Move, "Move"),
                (Tool::Scale, "Scale"),
                (Tool::Rotate, "Rotate"),
            ]
            .into_iter()
            .enumerate()
            {
                button(
                    left + 6 + i as i32 * 101,
                    59,
                    99,
                    label,
                    Choose(tool),
                    self.tool == tool,
                )
            }
            button(
                left + 311,
                59,
                78,
                &format!("{}   Reset", self.layout.keys[3] as char),
                ResetTool,
                false,
            );
            button(r - 99, 59, 93, "Play Here", PlayHere, false);
            if r - left > 624 {
                button(
                    left + 404,
                    59,
                    103,
                    "Lighting",
                    Dock(4),
                    self.browser && self.layout.dock == 4,
                );
            }
            if r - left > 943 {
                g.text(
                    left + 523,
                    64,
                    DIM,
                    match self.tool {
                        Tool::Move => "Drag axis   /   Shift for height",
                        Tool::Scale => "Drag center for uniform scale",
                        Tool::Rotate => "Drag ring   /   Shift snaps 15 degrees",
                    },
                );
            }
        }
        if self.stats {
            let left = r - 362;
            let fps = if self.fps == 0. {
                "--".into()
            } else {
                format!("{:.0}", self.fps)
            };
            g.block(left + 12, top + 12, 337, 48, BASE);
            g.text(
                left + 22,
                top + 17,
                ACCENT,
                &format!(
                    "{} FPS    Frame {:.2} ms   {} tris",
                    fps, self.ms, self.frame.tris
                ),
            );
            g.text(
                left + 22,
                top + 37,
                DIM,
                &format!(
                    "{} visible     {} culled     {} proxies",
                    self.frame.visible, self.frame.culled, self.frame.proxies
                ),
            );
            button(left + 12, top + 63, 103, &self.perf.label(), Scale, false);
            button(
                left + 119,
                top + 63,
                81,
                "Profiler",
                Expand,
                self.perf.expanded,
            );
            let cap = if self.limit == 0 {
                "Uncapped".into()
            } else {
                format!("Limit  {} FPS", self.limit)
            };
            button(left + 204, top + 63, 145, &cap, FrameLimit, self.limit != 0);
            if self.perf.expanded {
                g.block(left + 12, top + 94, 337, 154, BASE);
                g.text(
                    left + 22,
                    top + 221,
                    DIM,
                    &format!(
                        "Graphs {}   Bakes {}   {:.1} MiB",
                        self.frame.cached_graphs(),
                        self.frame.material_bakes,
                        self.frame.material_bytes() as f32 / 1048576.
                    ),
                );
                let mb = self.lib.bytes as f32 / 1048576.;
                g.text(
                    left + 22,
                    top + 101,
                    TEXT,
                    &format!(
                        "{} x {}    P95  {:.2} ms   {:.1} MiB assets",
                        self.frame.w,
                        self.frame.h,
                        self.perf.percentile(),
                        mb
                    ),
                );
                for (j, &ms) in self.perf.samples.iter().enumerate() {
                    let bar = (ms * 1.7).round().clamp(1., 46.) as i32;
                    g.block(
                        left + 22 + j as i32 * 3,
                        top + 172 - bar,
                        2,
                        bar,
                        if ms > 16.67 { 0xe59972 } else { ACCENT },
                    );
                }
                g.text(
                    left + 22,
                    top + 179,
                    DIM,
                    &format!(
                        "Render {:.2} ms   Host buffers {:.1} MiB",
                        self.render_ms,
                        (self.frame.buffer_bytes() + self.perf.presentation.bytes()) as f32
                            / 1048576.
                    ),
                );
                g.text(
                    left + 22,
                    top + 200,
                    DIM,
                    &format!(
                        "GPU {}    Readback {:.2} MiB",
                        self.frame
                            .dispatch_ms()
                            .map_or_else(|| "--".to_string(), |ms| format!("{ms:.3} ms")),
                        self.frame.readback_bytes() as f32 / 1048576.
                    ),
                );
            }
        }
        if let Some(reason) = &self.frame.backend_error {
            g.soft(left + 12, top + 230, 410, 28, BASE);
            g.text(
                left + 20,
                top + 235,
                0xffbc69,
                &format!("CPU fallback   {}", short(reason, 37)),
            );
        }
        if self.frame.limited {
            g.text(
                left + 12,
                bottom - 67,
                0xffbc69,
                "Raster budget reached. Zoom out.",
            )
        }
        if play {
            g.block(
                0,
                49,
                w,
                3,
                if self.runtime.as_ref().unwrap().paused {
                    ACCENT
                } else {
                    0x75dfaa
                },
            );
            if self.scene.game.bay {
                return;
            }
            g.block(14, h - 43, 482, 29, BASE);
            g.text(
                24,
                h - 37,
                TEXT,
                "WASD   Move      Space   Pause      R   Restart      Esc   Stop",
            );
            return;
        }
        g.block(0, 52, left - 1, bottom - 52, PANEL);
        g.text(
            left - 26 - g.measure(&count.to_string()),
            65,
            DIM,
            &count.to_string(),
        );
        g.icon(16, 65, Icon::Layers, ACCENT, PANEL);
        g.strong(40, 62, TEXT, "Outliner");
        g.block(14, 92, left - 28, 1, LINE);
        let search = input::Field::Objects;
        let editing = self.field == Some(search);
        let empty = self.object_filter.is_empty();
        let label = if editing {
            format!("{}|", self.object_filter)
        } else if empty {
            "Filter objects".into()
        } else {
            self.object_filter.clone()
        };
        let width = left - if empty { 20 } else { 51 };
        button(9, 99, width, &label, Field(search), editing);
        if !empty {
            button(left - 37, 99, 27, "x", ClearObjects, false);
        }
        let rows = ((bottom - 175) / 31).max(1) as usize;
        self.scroll = self.scroll.min(count.saturating_sub(rows));
        if count == 0 {
            g.text(
                16,
                144,
                DIM,
                if self.scene.objects.is_empty() {
                    "Empty scene"
                } else {
                    "No matching objects"
                },
            );
        }
        for row in self.scroll..count.min(self.scroll + rows) {
            let i = matches.as_ref().map_or(row, |hits| hits[row]);
            let o = &self.scene.objects[i];
            let icon = match o.behavior {
                _ if o.surface.hidden => "H",
                _ if o.surface.locked => "L",
                _ if self.marked.contains(&o.id) => "*",
                Behavior::Pickup => "+",
                Behavior::Hover => "~",
                Behavior::Spin => "@",
                _ if o.asset.is_some() => "M",
                _ => "#",
            };
            button(
                9,
                134 + 31 * (row - self.scroll) as i32,
                left - 20,
                icon,
                Select(i),
                i == self.sel || self.marked.contains(&o.id),
            )
        }
        g.block(12, bottom - 48, left - 24, 1, LINE);
        button(9, bottom - 40, left - 105, "Reset view", Home, false);
        button(left - 90, bottom - 40, 80, "Road", Road, self.scene.road);
        g.block(r + 1, 52, w - r - 1, h - 82, PANEL);
        button(
            r + 8,
            58,
            86,
            "Transform",
            MaterialTab(false),
            !self.game_tab && !self.material,
        );
        button(
            r + 98,
            58,
            73,
            "Material",
            MaterialTab(true),
            !self.game_tab && self.material,
        );
        button(r + 175, 58, 57, "Game", GameTab, self.game_tab);
        if self.game_tab {
            g.text(r + 15, 105, DIM, "PLAY MODE");
            button(
                r + 14,
                129,
                208,
                if self.scene.game.free_camera {
                    "Free camera   /   WASD + QE"
                } else {
                    "Driving   /   WASD"
                },
                FreeCamera,
                true,
            );
            let [x, z, yaw] = self.scene.game.spawn;
            g.text(
                r + 15,
                170,
                DIM,
                &format!("Spawn  {:.1}   {:.1}   {:.0} deg", x, z, yaw),
            );
            button(r + 14, 199, 139, "Set from camera", SetSpawn, false);
            button(r + 158, 199, 64, "Reset", ResetSpawn, false);
            if let Some(o) = self.scene.objects.get(self.sel) {
                g.text(r + 15, 250, DIM, "OBJECT BEHAVIOR");
                g.text(r + 15, 276, TEXT, &short(&o.name, 24));
                for (j, (t, kind)) in [
                    ("Static", Behavior::Static),
                    ("Spin", Behavior::Spin),
                    ("Hover", Behavior::Hover),
                    ("Pickup", Behavior::Pickup),
                ]
                .into_iter()
                .enumerate()
                {
                    button(
                        r + 14 + (j as i32 % 2) * 107,
                        306 + (j as i32 / 2) * 34,
                        101,
                        t,
                        SetBehavior(kind),
                        o.behavior == kind,
                    );
                }
                g.text(r + 15, 390, DIM, "Degrees / sec");
                let f = input::Field::Number(9);
                button(
                    r + 125,
                    384,
                    97,
                    &Self::display(self.field, &self.text, f, &format!("{:.1}", o.rate)),
                    Field(f),
                    self.field == Some(f),
                );
                g.text(r + 15, 428, DIM, &format!("ID {}   Parent", o.id));
                let parent = input::Field::Number(12);
                button(
                    r + 125,
                    422,
                    97,
                    &Self::display(
                        self.field,
                        &self.text,
                        parent,
                        &o.parent.unwrap_or(0).to_string(),
                    ),
                    Field(parent),
                    self.field == Some(parent),
                );
                button(
                    r + 15,
                    463,
                    207,
                    "Drop   /   root box",
                    SetBehavior(Behavior::Drop),
                    o.behavior == Behavior::Drop,
                );
                g.text(r + 15, 497, DIM, "R restarts the simulation.");
            }
        } else if let Some(o) = self.scene.objects.get(self.sel) {
            let panel = w - r - 28;
            let name = input::Field::Name;
            button(
                r + 14,
                90,
                panel,
                &Self::display(self.field, &self.text, name, &short(&o.name, 22)),
                Field(name),
                self.field == Some(name),
            );
            g.block(r + 14, 122, panel, 1, TILE);
            if self.material && self.lighting_page {
                let m = o.surface.pbr.unwrap_or_default();
                button(r + 14, 130, 101, "Base color", LightingPage, false);
                button(
                    r + 121,
                    130,
                    101,
                    if o.surface.pbr.is_some() {
                        "PBR   On"
                    } else {
                        "PBR   Off"
                    },
                    FinishToggle,
                    o.surface.pbr.is_some(),
                );
                for (i, (name, v)) in [
                    ("Roughness", m.roughness),
                    ("Metallic", m.metallic),
                    ("Ambient AO", m.ao),
                    ("Emission", m.emission),
                    ("Light power", m.power),
                    ("Scene EV", self.scene.game.exposure),
                ]
                .into_iter()
                .enumerate()
                {
                    let field = input::Field::Number(13 + i);
                    let y = 166 + i as i32 * 34;
                    g.text(r + 15, y + 5, DIM, name);
                    button(
                        r + 120,
                        y,
                        102,
                        &Self::display(self.field, &self.text, field, &format!("{v:.2}")),
                        Field(field),
                        self.field == Some(field),
                    );
                }
                button(
                    r + 14,
                    374,
                    208,
                    &format!("Light    /    {:?}", m.light),
                    CycleLamp,
                    m.light != openworld_engine::lighting::Kind::Off,
                );
                button(
                    r + 14,
                    408,
                    101,
                    if m.sphere { "Sphere" } else { "Mesh" },
                    Sphere,
                    m.sphere,
                );
                button(
                    r + 121,
                    408,
                    101,
                    if m.clamp { "Clamp" } else { "Repeat" },
                    Address,
                    m.clamp,
                );
                button(
                    r + 14,
                    442,
                    101,
                    if m.opaque { "Opaque" } else { "Mask" },
                    Alpha,
                    m.opaque,
                );
                button(r + 121, 442, 101, "Reset", ResetMaterial, false);
                button(
                    r + 14,
                    480,
                    208,
                    "Scene lighting",
                    Dock(4),
                    self.browser && self.layout.dock == 4,
                );
                g.text(r + 15, 511, DIM, "Exposure -8 to +8 EV");
            } else if self.material {
                let tex = o
                    .texture
                    .as_ref()
                    .and_then(|id| self.lib.ids.get(id))
                    .map(|&i| &self.lib.items[i]);
                g.text(r + 15, 138, DIM, "BASE COLOR");
                if let Some(it) = tex {
                    g.image(r + 14, 165, 64, 64, &it.preview);
                    g.text(r + 85, 165, TEXT, &short(&it.name, 16));
                    if let Data::Image(t) = &*it.data {
                        g.text(r + 85, 189, DIM, &format!("{} x {}", t.w, t.h))
                    }
                } else {
                    g.text(r + 15, 176, TEXT, "Click a texture in Content.")
                }
                button(r + 14, 244, 208, "Clear texture", ClearTexture, false);
                let f = input::Field::Tint;
                g.text(r + 15, 287, DIM, "Tint RGB");
                g.block(r + 82, 282, 27, 27, o.surface.tint.unwrap_or(0xffffff));
                let hex = o
                    .surface
                    .tint
                    .map(|c| format!("#{c:06X}"))
                    .unwrap_or("Default".into());
                button(
                    r + 116,
                    282,
                    106,
                    &Self::display(self.field, &self.text, f, &hex),
                    Field(f),
                    self.field == Some(f),
                );
                for j in 0..2 {
                    let f = input::Field::Number(7 + j);
                    let y = 318 + 36 * j as i32;
                    g.text(r + 15, y + 4, DIM, ["U repeat", "V repeat"][j]);
                    button(
                        r + 116,
                        y,
                        106,
                        &Self::display(
                            self.field,
                            &self.text,
                            f,
                            &format!("{:.2}", o.surface.uv[j]),
                        ),
                        Field(f),
                        self.field == Some(f),
                    )
                }
                button(r + 14, 400, 208, "Reset material", ResetMaterial, false);
                button(
                    r + 14,
                    438,
                    208,
                    "PBR   /   Lighting",
                    LightingPage,
                    o.surface.pbr.is_some(),
                );
                button(
                    r + 14,
                    481,
                    208,
                    if o.surface.collision {
                        "Box collision    ON"
                    } else {
                        "Box collision    OFF"
                    },
                    ToggleCollision,
                    o.surface.collision,
                );
            } else {
                g.strong(
                    r + 15,
                    133,
                    TEXT,
                    match self.tool {
                        Tool::Move => "Position",
                        Tool::Scale => "Scale",
                        Tool::Rotate => "Rotation",
                    },
                );
                button(
                    w - 108,
                    130,
                    94,
                    &format!("Step  {:.1}", self.step),
                    Step,
                    false,
                );
                for (i, val) in o
                    .position
                    .into_iter()
                    .chain(o.scale)
                    .chain([o.rotation, o.tilt[0], o.tilt[1]])
                    .enumerate()
                {
                    let y = 162 + i as i32 * 29 + (i / 3) as i32 * 6;
                    if i % 3 == 0 {
                        let selected = matches!(
                            (i, self.tool),
                            (0, Tool::Move) | (3, Tool::Scale) | (6, Tool::Rotate)
                        );
                        if selected {
                            g.block(r + 6, y + 3, 2, 79, ACCENT)
                        }
                    }

                    g.text(
                        r + 15,
                        y + 4,
                        [0xff9d95, 0x93d8a4, 0x8dbdff][i % 3],
                        [
                            "X", "Y", "Z", "Size X", "Size Y", "Size Z", "Yaw", "Pitch", "Roll",
                        ][i],
                    );
                    let field = input::Field::Number(if i > 6 { i + 3 } else { i });
                    button(
                        r + 66,
                        y,
                        panel - 119,
                        &Self::display(
                            self.field,
                            &self.text,
                            field,
                            &short(&format!("{val:.2}"), 9),
                        ),
                        Field(field),
                        self.field == Some(field),
                    );
                    button(w - 78, y, 30, "-", Edit(i, -1.), false);
                    button(w - 44, y, 30, "+", Edit(i, 1.), false);
                }
                let third = (panel + 5) / 3;
                for (j, (t, a)) in [("Focus", Focus), ("Copy", Duplicate), ("Delete", Delete)]
                    .into_iter()
                    .enumerate()
                {
                    button(r + 14 + third * j as i32, 442, third - 5, t, a, false)
                }
                g.block(r + 14, 480, panel, 1, LINE);
                g.text(r + 15, 490, DIM, "Base color");
                g.soft(r + 100, 491, 15, 15, o.surface.tint.unwrap_or(0xffffff));
                let tex = o
                    .texture
                    .as_ref()
                    .map(|id| {
                        self.lib
                            .ids
                            .get(id)
                            .map(|&i| self.lib.items[i].name.as_str())
                            .unwrap_or("Missing texture")
                    })
                    .unwrap_or("Default");
                g.text(
                    r + 125,
                    490,
                    TEXT,
                    &g.fit(tex.rsplit(['/', '\\']).next().unwrap_or(tex), panel - 111),
                );
                button(r + 14, 517, panel, "Clear texture", ClearTexture, false);
            }
            if h > 640 {
                g.strong(r + 15, 563, TEXT, "Geometry");
                let info = match &o.asset {
                    _ if o.surface.pbr.is_some_and(|p| p.sphere) => {
                        "Sphere  /  Adaptive detail".into()
                    }
                    None => "Cube  /  12 tris".into(),
                    Some(id) => match self.lib.get(id) {
                        Some(Data::Model(m)) => format!("Mesh  /  {} tris", m.tris.len()),
                        _ => "Missing mesh".into(),
                    },
                };
                g.text(r + 15, 588, DIM, &info);
            }
        }
        if self.browser && self.layout.dock != 0 && !self.levels.show {
            let y = bottom + 1;
            g.block(0, y, r, tray - 31, PANEL);
            button(12, y + 8, 92, "Content", Dock(0), false);
            button(110, y + 8, 92, "Console", Dock(1), self.layout.dock == 1);
            button(208, y + 8, 106, "Timeline", Dock(2), self.layout.dock == 2);
            #[cfg(windows)]
            if r > 700 && self.layout.dock < 3 {
                button(r - 102, y + 8, 90, "Float", Detach, false);
            }
            if self.layout.dock == 4 {
                let live = self.scene.game.live_gi;
                let baked = self.scene.irradiance.is_some();
                let hour = self.scene.game.hour;
                let kelvin = self
                    .scene
                    .objects
                    .get(self.sel)
                    .and_then(|o| o.surface.pbr)
                    .map_or(0, |m| m.kelvin);
                button(324, y + 8, 92, "Lighting", Dock(4), true);
                button(425, y + 8, 117, "Light gallery", Gallery, false);
                button(
                    550,
                    y + 8,
                    112,
                    if self.light_job.is_some() {
                        "Working..."
                    } else {
                        "Path PNG"
                    },
                    PathCapture,
                    false,
                );
                if r >= 818 {
                    button(
                        676,
                        y + 8,
                        124,
                        match self.frame.edge_aa {
                            None => "Edge AA   Auto",
                            Some(false) => "Edge AA   Off",
                            Some(true) => "Edge AA   On",
                        },
                        EdgeAA,
                        self.frame.edge_aa.unwrap_or(self.frame.gi.ready()),
                    );
                }
                g.block(12, y + 43, r - 24, 1, TILE);
                g.text(18, y + 56, DIM, "INDIRECT");
                for (i, (label, a, on)) in [
                    ("Off", GiOff, !live && !baked),
                    ("Live", LiveGi, live),
                    ("Bake", BakeGi, baked),
                ]
                .into_iter()
                .enumerate()
                {
                    button(122 + 79 * i as i32, y + 51, 72, label, a, on);
                }
                let state = if let Some(e) = &self.frame.gi.error {
                    short(e, 38)
                } else if self.frame.gi.pending() {
                    "Updating 144 probes...".into()
                } else if live {
                    format!(
                        "144 probes   /   {} captures   /   {:.1} ms",
                        self.frame.gi.reflection_count(),
                        self.frame.gi.ms
                    )
                } else if baked {
                    format!(
                        "144 probes   /   {} captures   /   Baked",
                        self.frame.gi.reflection_count()
                    )
                } else {
                    "Ambient only".into()
                };
                g.text(368, y + 56, ACCENT, &state);
                g.text(18, y + 93, DIM, "SUN / SKY");
                for (i, (label, value)) in [
                    ("Default", None),
                    ("Dawn", Some(6)),
                    ("Noon", Some(12)),
                    ("Gold", Some(17)),
                    ("Night", Some(22)),
                ]
                .into_iter()
                .enumerate()
                {
                    button(
                        122 + 79 * i as i32,
                        y + 88,
                        72,
                        label,
                        Hour(value),
                        hour == value,
                    );
                }
                button(
                    519,
                    y + 88,
                    142,
                    "Sun shadows",
                    SunShadows,
                    self.scene.game.sun_shadows,
                );
                g.text(18, y + 130, DIM, "LAMP");
                for (i, k) in [0, 2200, 3200, 4500, 6500, 9000].into_iter().enumerate() {
                    let label = if k == 0 {
                        "Tint".into()
                    } else {
                        format!("{k} K")
                    };
                    button(
                        122 + 91 * i as i32,
                        y + 125,
                        84,
                        &label,
                        Kelvin(k),
                        k == kelvin,
                    );
                }
                if r > 855 {
                    g.block(680, y + 51, 1, 100, TILE);
                    g.text(696, y + 57, DIM, "SCENE TIME");
                    g.text(
                        696,
                        y + 89,
                        TEXT,
                        &hour.map_or("Default".into(), |h| format!("{h:02}:00")),
                    );
                    g.text(696, y + 127, DIM, "Ctrl+P   Hour 16");
                }
            } else if self.layout.dock == 3 {
                use openworld_engine::graph::{NAMES, Node::*};
                button(324, y + 8, 92, "Graph", Dock(3), true);
                button(423, y + 8, 72, "Zoom", GraphZoom, self.graph_zoom);
                button(502, y + 8, 72, "WGSL", GraphExport, false);
                button(581, y + 8, 72, "Clear", GraphEdit(9), false);
                let graph = self
                    .scene
                    .objects
                    .get(self.sel)
                    .and_then(|o| o.surface.graph.as_ref());
                for (i, name) in NAMES.iter().enumerate() {
                    button(
                        12 + i as i32 * 145,
                        y + 43,
                        138,
                        name,
                        GraphEdit(i as u8),
                        graph.is_some_and(|g| g.version == 1 && g.preset == i as u8),
                    );
                }
                if r > 780 {
                    button(662, y + 8, 110, "Canvas", Board, self.board.open);
                }
                let wiring = input::Field::Wiring;
                button(
                    596,
                    y + 43,
                    103,
                    "Wiring",
                    Field(wiring),
                    self.field == Some(wiring),
                );
                if self.field == Some(wiring) || graph.is_some_and(|g| g.version == 2) {
                    let line = if self.field == Some(wiring) {
                        format!("{}|", self.text)
                    } else {
                        graph.unwrap().wiring()
                    };
                    let skip = line
                        .chars()
                        .count()
                        .saturating_sub(((r - 40) / 8).max(10) as usize);
                    g.text(
                        18,
                        y + 85,
                        ACCENT,
                        &line.chars().skip(skip).collect::<String>(),
                    );
                    g.text(
                        18,
                        y + 112,
                        TEXT,
                        "u4 c0 #ff0000 #00ff00 m2,3,1 o4   /   Enter applies   Esc cancels",
                    );
                    g.text(18,y+136,DIM,"Zero-based ports   u UV   c checker   b bands   n noise   m mix   o output");
                } else if let Some(graph) = graph {
                    let width = if self.graph_zoom {
                        ((r - 42) / 4).min(230)
                    } else {
                        ((r - 42) / 4).min(160)
                    };
                    let nodes = &graph.nodes;
                    let titles = [
                        format!("{:?}", nodes[0]),
                        match nodes[1] {
                            Noise(_) => "Noise",
                            Checker(_) => "Checker",
                            _ => "Bands",
                        }
                        .to_string(),
                        "Swap A / B".into(),
                        match nodes[5] {
                            Output(2) => "Color A",
                            Output(3) => "Color B",
                            _ => "Mix > PBR",
                        }
                        .to_string(),
                    ];
                    g.block(20, y + 112, width * 3 + 12, 2, 0x68dbc6);
                    for i in 0..4 {
                        let x = 12 + i * (width + 6);
                        g.block(x, y + 80, width - 6, 75, BASE);
                        g.text(
                            x + 7,
                            y + 85,
                            ACCENT,
                            ["UV SCALE", "PATTERN", "COLORS", "OUTPUT"][i as usize],
                        );
                        button(
                            x + 6,
                            y + 110,
                            width - 18,
                            &titles[i as usize],
                            GraphEdit(i as u8 + 4),
                            false,
                        );
                        if i == 2 {
                            for j in 0..2 {
                                if let Color(c) = nodes[2 + j] {
                                    g.block(
                                        x + 7 + j as i32 * (width / 2 - 9),
                                        y + 141,
                                        width / 2 - 11,
                                        9,
                                        c,
                                    );
                                }
                            }
                        }
                    }
                } else {
                    g.text(
                        16,
                        y + 94,
                        DIM,
                        "Choose a preset to connect UV, pattern, colors and PBR output.",
                    );
                }
            } else if self.layout.dock == 1 {
                g.text(337, y + 13, DIM, "SESSION   /   Latest messages first");
                for (i, msg) in self
                    .messages
                    .iter()
                    .rev()
                    .take(((tray - 76) / 23) as usize)
                    .enumerate()
                {
                    let line = y + 44 + i as i32 * 23;
                    g.text(18, line, DIM, &format!("{:03}", self.messages.len() - i));
                    g.text(
                        67,
                        line,
                        if i == 0 { ACCENT } else { TEXT },
                        &short(msg, ((r - 82) / 8) as usize),
                    );
                }
            } else {
                let current = self.history.len();
                let total = current + self.redo.len();
                g.text(
                    337,
                    y + 13,
                    DIM,
                    &format!("EDIT HISTORY   /   Revision {current} of {total}"),
                );
                let cols = ((r - 28) / 76).max(1) as usize;
                let slots = cols * ((tray - 82) / 34).max(1) as usize;
                let start = current
                    .saturating_sub(slots / 2)
                    .min((total + 1).saturating_sub(slots));
                for (j, i) in (start..=total).take(slots).enumerate() {
                    button(
                        14 + (j % cols) as i32 * 76,
                        y + 45 + (j / cols) as i32 * 34,
                        70,
                        &format!("#{i:02}"),
                        Revision(i),
                        i == current,
                    );
                }
            }
        } else if self.browser && self.levels.show {
            let y = bottom + 1;
            g.block(0, y, r, tray - 31, PANEL);
            g.text(14, y + 13, ACCENT, "LEVELS");
            button(98, y + 8, 80, "Blank", Blank, false);
            button(186, y + 8, 104, "Demo track", Demo, false);
            let f = input::Field::Snapshot;
            button(
                300,
                y + 8,
                190,
                &Self::display(self.field, &self.text, f, "Save copy as..."),
                Field(f),
                self.field == Some(f),
            );
            button(498, y + 8, 85, "City Run", District, false);
            if r > 960 {
                button(717, y + 8, 137, "Meridian Bay", Bay, false);
            }
            if r > 820 {
                button(591, y + 8, 118, "Material Lab", Lab, false);
            }
            let slots = (((r - 20) / 210).max(1) * 3) as usize;
            let pages = self.levels.paths.len().div_ceil(slots).max(1);
            self.levels.page = self.levels.page.min(pages - 1);
            if pages > 1 {
                button(r - 94, y + 8, 31, "<", NextLevel(-1), false);
                button(r - 51, y + 8, 31, ">", NextLevel(1), false);
            }
            if self.levels.paths.is_empty() {
                g.text(
                    14,
                    y + 63,
                    TEXT,
                    "Click Save copy as..., enter a name and press Enter.",
                );
                g.text(
                    14,
                    y + 91,
                    DIM,
                    "Unsaved changes are backed up once a minute. Opening a level can be undone.",
                );
            }
            for (j, (i, path)) in self
                .levels
                .paths
                .iter()
                .enumerate()
                .skip(self.levels.page * slots)
                .take(slots)
                .enumerate()
            {
                button(
                    12 + 210 * (j / 3) as i32,
                    y + 48 + 34 * (j % 3) as i32,
                    200,
                    &short(&path.file_stem().unwrap_or_default().to_string_lossy(), 23),
                    Load(i),
                    false,
                )
            }
        } else if self.browser {
            let y = bottom + 1;
            g.block(0, y, r, tray - 31, PANEL);
            let reserve = if self.lib.items.len() > ((r - 20) / 124).max(1) as usize {
                100
            } else {
                6
            };
            for (ix, (name, action)) in [
                ("Console", Dock(1)),
                ("Timeline", Dock(2)),
                ("Graph", Dock(3)),
                ("Favorites", Filter(3)),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 657 + ix as i32 * 89;
                if x + 85 <= r - reserve {
                    button(x, y + 8, 85, name, action, ix == 3 && self.filter == 3)
                }
            }
            for (i, t) in ["All", "Meshes", "Textures"].into_iter().enumerate() {
                button(
                    168 + i as i32 * 80,
                    y + 8,
                    75,
                    t,
                    Filter(i as u8),
                    self.filter == i as u8,
                )
            }
            #[cfg(windows)]
            button(418, y + 8, 78, "Import", Import, true);
            #[cfg(not(windows))]
            button(418, y + 8, 78, "Folder", Folder, false);
            #[cfg(windows)]
            if r - reserve > 653 {
                button(583, y + 8, 70, "Folder", Folder, false);
            }
            let find = input::Field::Find;
            let q = if self.query.is_empty() {
                "Search assets"
            } else {
                &self.query
            };
            let search = if self.field == Some(find) {
                format!("{}|", self.query)
            } else {
                q.into()
            };
            button(
                10,
                y + 8,
                146,
                &short(&search, 16),
                Field(find),
                self.field == Some(find),
            );
            button(504, y + 8, 76, "Refresh", Refresh, false);
            let list: Vec<_> = self
                .lib
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| {
                    self.query.is_empty()
                        || i.name.to_lowercase().contains(&self.query.to_lowercase())
                })
                .filter(|(_, i)| {
                    self.filter == 0
                        || (self.filter == 3 && self.layout.favorites.contains(&i.id))
                        || self.filter
                            == if matches!(*i.data, Data::Model(_)) {
                                1
                            } else {
                                2
                            }
                })
                .collect();
            let cols = ((r - 20) / 124).max(1) as usize;
            let slots = cols * (1 + (tray - 193) / 120) as usize;
            let pages = list.len().div_ceil(slots).max(1);
            self.page = self.page.min(pages - 1);
            if pages > 1 {
                button(r - 94, y + 8, 31, "<", Page(-1), false);
                button(r - 51, y + 8, 31, ">", Page(1), false);
            }
            if list.is_empty() {
                g.text(
                    18,
                    y + 66,
                    ACCENT,
                    "No results. Open Folder, copy OBJ / GLB / FBX / STL or PNG / JPG / BMP / TGA, then Refresh.",
                );
                g.text(
                    18,
                    y + 94,
                    DIM,
                    if cfg!(windows) {
                        "Or drop files from Explorer onto this window."
                    } else {
                        "Click a mesh to place it or a texture to apply it."
                    },
                );
            }
            for (j, (i, item)) in list
                .into_iter()
                .skip(self.page * slots)
                .take(slots)
                .enumerate()
            {
                let x = 12 + (j % cols) as i32 * 124;
                let y = y + (j / cols) as i32 * 120;
                let b = rect(x, y + 43, 117, 112);
                let hover = (x..x + 117).contains(&self.pointer.0)
                    && (y + 43..y + 155).contains(&self.pointer.1);
                g.soft(x, y + 43, 117, 112, if hover { HOVER } else { 0x1d2839 });
                g.block(x + 2, y + 45, 113, 65, WELL);
                g.block(
                    x,
                    y + 109,
                    117,
                    2,
                    if matches!(*item.data, Data::Model(_)) {
                        ACCENT
                    } else {
                        0xb6a5ff
                    },
                );
                g.image(x + 26, y + 46, 64, 64, &item.preview);
                let (tag, color) = match &*item.data {
                    Data::Model(m) => (format!("+  {} tris", m.tris.len()), ACCENT),
                    Data::Image(t) => (format!("{} x {}", t.w, t.h), 0xb6a5ff),
                };
                g.text(
                    x + 7,
                    y + 111,
                    TEXT,
                    &short(
                        &item.path.file_name().unwrap_or_default().to_string_lossy(),
                        13,
                    ),
                );
                g.text(x + 8, y + 132, DIM, &tag);
                g.soft(x + 99, y + 137, 7, 7, color);
                if self.layout.favorites.contains(&item.id) {
                    g.icon(x + 96, y + 48, Icon::Star, 0xffcf78, WELL);
                }
                self.buttons.push((b, Use(i)));
            }
        }

        if let Some(preview) = &self.inspect {
            let i = preview.index;
            let it = &self.lib.items[i];
            let x = w / 2 - 331;
            let y = h / 2 - 193;
            g.block(x - 4, y - 4, 670, 394, BASE);
            g.block(x, y, 662, 386, PANEL);
            g.block(x, y, 662, 2, ACCENT);
            g.text(x + 18, y + 14, TEXT, &short(&it.name, 65));
            g.image(
                x + 18,
                y + 47,
                inspect::SIZE,
                inspect::SIZE,
                &preview.pixels,
            );
            g.text(x + 20, y + 357, DIM, "Mouse wheel   Zoom      Esc   Close");
            let (tag, details, verb) = match &*it.data {
                Data::Model(m) => (
                    "STATIC MESH",
                    format!(
                        "{} triangles   /   {}",
                        m.tris.len(),
                        if m.embedded.is_some() {
                            "Embedded texture"
                        } else {
                            "No embedded texture"
                        }
                    ),
                    "Place in scene",
                ),
                Data::Image(t) => (
                    "TEXTURE",
                    format!(
                        "{} x {}    /    {:.2} MiB",
                        t.w,
                        t.h,
                        t.rgb.len() as f32 / 1048576.
                    ),
                    "Apply to selection",
                ),
            };
            g.text(x + 342, y + 57, ACCENT, tag);
            g.text(x + 342, y + 84, TEXT, &details);
            let count = self
                .scene
                .objects
                .iter()
                .filter(|o| {
                    o.asset.as_ref() == Some(&it.id)
                        || o.texture.as_ref() == Some(&it.id)
                        || o.surface.normal.as_ref() == Some(&it.id)
                })
                .count();
            g.text(x + 342, y + 112, DIM, &format!("Used by {count} objects"));
            self.buttons.clear();
            let mut control = |dx, dy, width, t: &str, a| {
                let area = rect(x + dx, y + dy, width, 29);
                g.fill(area, TILE);
                g.text(x + dx + 10, y + dy + 5, TEXT, t);
                self.buttons.push((area, a))
            };
            control(
                452,
                8,
                119,
                if self.layout.favorites.contains(&it.id) {
                    "Unfavorite"
                } else {
                    "Favorite"
                },
                Favorite(i),
            );
            control(579, 8, 66, "Close", ClosePreview);
            control(342, 151, 284, verb, Use(i));
            if matches!(*it.data, Data::Model(_)) {
                control(342, 188, 284, "Replace mesh on selection", Replace(i));
                control(342, 316, 138, "Rotate left", Turn(-0.4));
                control(488, 316, 138, "Rotate right", Turn(0.4));
            } else {
                control(342, 188, 284, "Apply as normal map", Normal(Some(i)));
            }
            control(342, 225, 284, "Find next use in scene", Usage(i));
            control(342, 262, 284, "Filter by folder", ShowFolder(i));
        }
        if self.inspect.is_none() {
            let (x, y) = self.pointer;
            g.block(
                left - 2,
                94,
                3,
                bottom - 94,
                if (x - left).abs() <= 3 || self.layout.active == Some(true) {
                    ACCENT
                } else {
                    BASE
                },
            );
            g.block(
                r - 1,
                94,
                3,
                h - 124,
                if (x - r).abs() <= 3 || self.layout.right_drag {
                    ACCENT
                } else {
                    BASE
                },
            );
            if self.browser {
                g.block(
                    0,
                    bottom - 1,
                    r,
                    3,
                    if (y - bottom).abs() <= 3 || self.layout.active == Some(false) {
                        ACCENT
                    } else {
                        BASE
                    },
                );
            }
        }
        g.block(0, h - 29, w, 29, BASE);
        if let Some(d) = &self.drag
            && d.started
            && let Some(o) = self.scene.objects.get(self.sel)
        {
            let v = match self.tool {
                Tool::Move => o.position,
                Tool::Scale => o.scale,
                Tool::Rotate => [o.tilt[0], o.rotation, o.tilt[1]],
            };
            g.soft(left + 132, bottom - 39, 292, 27, BASE);
            g.text(
                left + 142,
                bottom - 34,
                ACCENT,
                &format!("X  {:.2}      Y  {:.2}      Z  {:.2}", v[0], v[1], v[2]),
            );
        }
        if self.notice.is_some_and(|t| t.elapsed().as_millis() < 1900) {
            let width = (g.measure(&self.status) + 30).min(w - 414);
            g.soft(6, h - 27, width, 24, ON);
            g.block(6, h - 23, 2, 16, ACCENT);
        }
        g.text(
            16,
            h - 24,
            if self.lib.errors.is_empty() {
                ACCENT
            } else {
                0xffae85
            },
            &g.fit(&self.status, w - 444),
        );
        let n = self.lib.errors.len() + self.catalog.missing.len();
        if self.inspect.is_none() && (n > 0 || !self.catalog.replacements.is_empty()) {
            for (x, label, action) in [
                (w - 355, format!("Issues: {n}"), Issue),
                (
                    w - 195,
                    format!("Relink: {}", self.catalog.replacements.len()),
                    Relink,
                ),
            ] {
                if matches!(action, Issue) && n == 0
                    || matches!(action, Relink) && self.catalog.replacements.is_empty()
                {
                    continue;
                }
                let b = rect(x, h - 27, 142, 24);
                g.fill(b, TILE);
                g.text(x + 10, h - 24, 0xffbd73, &label);
                self.buttons.push((b, action));
            }
        } else {
            g.text(
                w - 401,
                h - 24,
                DIM,
                "Arrows   Adjust    Shift + Up/Down   Z    Ctrl+Z   Undo",
            );
        }
        if !play
            && self.field.is_none()
            && self.inspect.is_none()
            && self.drag.is_none()
            && self.fly.anchor.is_none()
        {
            let (px, py) = self.pointer;
            let hint = self
                .buttons
                .iter()
                .find(|(b, _)| (b.left..b.right).contains(&px) && (b.top..b.bottom).contains(&py))
                .and_then(|(_, a)| match a {
                    Choose(tool) => Some(tool.hint()),
                    Select(_) => Some("Right click for object actions"),
                    Field(input::Field::Objects) => {
                        Some("Search by name or #ID    /    Enter selects first match")
                    }
                    Use(_) => Some("Click to apply / Right click for preview"),
                    ResetTool => Some("Reset only the current transform tool"),
                    Play => Some("F5 to test the scene / Esc to return"),
                    Planet => Some("Explore an Earth-sized procedural planet"),
                    Stats => Some("Frame time and renderer statistics"),
                    RendererSwitch => Some("Switch CPU / D3D11 renderer   F8"),
                    Field(input::Field::Command) => {
                        Some("Search commands, assets and objects   Ctrl+P")
                    }
                    Save => Some("Save the active scene   Ctrl+S"),
                    Undo => Some("Undo the last edit   Ctrl+Z"),
                    Redo => Some("Redo the last edit   Ctrl+Y"),
                    MeshSnap => Some("Snap to the first triangle below the selection"),
                    _ => None,
                });
            if let Some(msg) = hint {
                let width = (msg.len() as i32 * 8 + 24).min(w - 16);
                let x = (px + 10).clamp(8, w - width - 8);
                let y = if py + 58 < h { py + 24 } else { py - 36 };
                g.soft(x, y, width, 28, BASE);
                g.text(x + 10, y + 5, TEXT, msg);
            }
        }
        if self.field == Some(input::Field::Command) {
            self.buttons.clear();
            let x = (w - 520) / 2;
            let y = 106;
            let entries = self.commands();
            g.soft(x, y, 520, 84 + entries.len().max(1) as i32 * 32, BASE);
            g.icon(x + 19, y + 13, Icon::Search, ACCENT, BASE);
            g.strong(x + 45, y + 10, TEXT, "Commands, objects and assets");
            g.text(x + 354, y + 12, DIM, "Enter   Run   Esc   Close");
            g.block(x + 12, y + 36, 496, 30, PANEL);
            g.text(x + 22, y + 42, TEXT, &format!("{}|", short(&self.text, 53)));
            if entries.is_empty() {
                g.text(x + 22, y + 81, DIM, "No matches");
            }
            for (i, (label, a)) in entries.into_iter().enumerate() {
                let top = y + 74 + i as i32 * 32;
                let hot = (x + 12..x + 508).contains(&self.pointer.0)
                    && (top..top + 30).contains(&self.pointer.1);
                g.soft(
                    x + 12,
                    top,
                    496,
                    30,
                    if hot {
                        HOVER
                    } else if i == self.command_row {
                        ON
                    } else {
                        PANEL
                    },
                );
                g.text(
                    x + 22,
                    top + 6,
                    if i == self.command_row { ACCENT } else { TEXT },
                    &short(&label, 54),
                );
                self.buttons.push((rect(x + 12, top, 496, 30), a));
            }
        }
    }
}

impl Canvas {
    pub(super) fn soft(&self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.block(x + 3, y, w - 6, h, color);
        self.block(x + 1, y + 1, w - 2, h - 2, color);
        self.block(x, y + 3, w, h - 6, color)
    }
}
