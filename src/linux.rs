use super::*;
use std::ffi::{c_char, c_ulong as Id, c_void};
use std::ptr::null;
type Display = *mut c_void;
type Gc = *mut c_void;
#[derive(Clone, Copy)]
pub(super) struct Rect {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

// Xlib ABI. XKeyEvent and XButtonEvent share the same prefix through detail.
#[repr(C)]
#[derive(Clone, Copy)]
struct Header {
    kind: i32,
    serial: Id,
    sent: i32,
    display: Display,
    window: Id,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct InputEvent {
    header: Header,
    root: Id,
    sub: Id,
    time: Id,
    x: i32,
    y: i32,
    root_x: i32,
    root_y: i32,
    state: u32,
    detail: u32,
    same_screen: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Configure {
    header: Header,
    window: Id,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Client {
    header: Header,
    message: Id,
    format: i32,
    data: [Id; 5],
}
#[repr(C)]
union Event {
    kind: i32,
    input: InputEvent,
    size: Configure,
    client: Client,
    pad: [Id; 24],
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const c_char) -> Display;
    fn XDefaultRootWindow(d: Display) -> Id;
    fn XDefaultScreen(d: Display) -> i32;
    fn XDefaultDepth(d: Display, s: i32) -> i32;
    fn XCreateSimpleWindow(
        d: Display,
        parent: Id,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        border: u32,
        line: Id,
        bg: Id,
    ) -> Id;
    fn XSelectInput(d: Display, w: Id, mask: std::ffi::c_long) -> i32;
    fn XStoreName(d: Display, w: Id, name: *const c_char) -> i32;
    fn XInternAtom(d: Display, name: *const c_char, only: i32) -> Id;
    fn XSetWMProtocols(d: Display, w: Id, list: *mut Id, n: i32) -> i32;
    fn XMapWindow(d: Display, w: Id) -> i32;
    fn XPending(d: Display) -> i32;
    fn XNextEvent(d: Display, e: *mut Event) -> i32;
    fn XLookupKeysym(e: *mut InputEvent, index: i32) -> Id;
    fn XKeysymToKeycode(d: Display, s: Id) -> u8;
    fn XQueryKeymap(d: Display, keys: *mut u8) -> i32;
    fn XCreateGC(d: Display, w: Id, mask: Id, values: *mut c_void) -> Gc;
    fn XCreatePixmap(d: Display, w: Id, width: u32, height: u32, depth: u32) -> Id;
    fn XFreePixmap(d: Display, p: Id) -> i32;
    fn XSetForeground(d: Display, g: Gc, color: Id) -> i32;
    fn XFillRectangle(d: Display, p: Id, g: Gc, x: i32, y: i32, w: u32, h: u32) -> i32;
    fn XDrawString(d: Display, p: Id, g: Gc, x: i32, y: i32, text: *const c_char, len: i32) -> i32;
    fn XDefaultVisual(d: Display, s: i32) -> *mut c_void;
    fn XCreateImage(
        d: Display,
        v: *mut c_void,
        depth: u32,
        format: i32,
        offset: i32,
        data: *mut c_char,
        w: u32,
        h: u32,
        pad: i32,
        stride: i32,
    ) -> *mut c_void;
    fn XPutImage(
        d: Display,
        buf: Id,
        g: Gc,
        img: *mut c_void,
        sx: i32,
        sy: i32,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
    ) -> i32;
    fn XDestroyImage(img: *mut c_void) -> i32;
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn XCopyArea(
        d: Display,
        src: Id,
        dst: Id,
        g: Gc,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        u: i32,
        v: i32,
    ) -> i32;
    fn XWarpPointer(
        d: Display,
        src: Id,
        dest: Id,
        sx: i32,
        sy: i32,
        w: u32,
        h: u32,
        x: i32,
        y: i32,
    ) -> i32;
    fn XFlush(d: Display) -> i32;
    fn XFreeGC(d: Display, g: Gc) -> i32;
    fn XCloseDisplay(d: Display) -> i32;
}

pub(super) struct Canvas(Display, Id, Gc);
impl Canvas {
    pub(super) fn ink(&self, c: u32) {
        unsafe {
            XSetForeground(self.0, self.2, c as Id);
        }
    }
    pub(super) fn fill(&self, r: Rect, c: u32) {
        self.ink(c);
        unsafe {
            XFillRectangle(
                self.0,
                self.1,
                self.2,
                r.left,
                r.top,
                (r.right - r.left) as u32,
                (r.bottom - r.top) as u32,
            );
        }
    }
    pub(super) fn measure(&self, t: &str) -> i32 {
        t.len() as i32 * 6
    }
    pub(super) fn strong(&self, x: i32, y: i32, color: u32, t: &str) {
        self.ink(color);
        self.label(x, y, t);
        self.label(x + 1, y, t)
    }
    pub(super) fn label(&self, x: i32, y: i32, t: &str) {
        unsafe {
            XDrawString(
                self.0,
                self.1,
                self.2,
                x,
                y + 12,
                t.as_ptr().cast(),
                t.len() as i32,
            );
        }
    }
    pub(super) fn image(&self, x: i32, y: i32, w: usize, h: usize, pixels: &[u32]) {
        assert_eq!(pixels.len(), w * h);
        unsafe {
            let d = self.0;
            let screen = XDefaultScreen(d);
            let depth = XDefaultDepth(d, screen);
            if !matches!(depth, 24 | 32) {
                return;
            }
            let len = std::mem::size_of_val(pixels);
            let data = malloc(len);
            if data.is_null() {
                return;
            }
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), data.cast(), pixels.len());
            let img = XCreateImage(
                d,
                XDefaultVisual(d, screen),
                depth as u32,
                2,
                0,
                data.cast(),
                w as u32,
                h as u32,
                32,
                (w * 4) as i32,
            );
            if img.is_null() {
                free(data);
                return;
            }
            XPutImage(d, self.1, self.2, img, 0, 0, x, y, w as u32, h as u32);
            XDestroyImage(img);
        }
    }
}
pub(super) fn run() {
    let mut app = Studio::new(match initial_scene() {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Scene::default(),
        Err(e) => {
            eprintln!("{PATH}: {e}");
            return;
        }
    });
    unsafe {
        let d = XOpenDisplay(null());
        if d.is_null() {
            eprintln!("X11 oder XWayland und DISPLAY erforderlich");
            std::process::exit(1);
        }
        let depth = XDefaultDepth(d, XDefaultScreen(d)) as u32;
        let (mut w, mut h) = (1220, 780);
        let win = XCreateSimpleWindow(d, XDefaultRootWindow(d), 0, 0, w, h, 0, 0, 0);
        let gc = XCreateGC(d, win, 0, std::ptr::null_mut());
        let mut buf = XCreatePixmap(d, win, w, h, depth);
        let mut close = XInternAtom(d, c"WM_DELETE_WINDOW".as_ptr(), 0);
        let protocols = XInternAtom(d, c"WM_PROTOCOLS".as_ptr(), 0);
        XSetWMProtocols(d, win, &mut close, 1);
        XStoreName(d, win, c"Ridgeline Engine   /   Studio".as_ptr());
        XSelectInput(
            d,
            win,
            1 | 4 | 8 | 64 | (1 << 8) | (1 << 15) | (1 << 17) | (1 << 21),
        );
        XMapWindow(d, win);
        let smoke = launch::smoke();
        let mut frames = 0;
        let mut focused = false;
        let mut confirm = false;
        'frames: loop {
            let start = Instant::now();
            while XPending(d) > 0 {
                let mut e = Event { pad: [0; 24] };
                XNextEvent(d, &mut e);
                match e.kind {
                    2 => {
                        let ctrl = e.input.state & 4 != 0;
                        if app.field.is_some() {
                            let sym = XLookupKeysym(&mut e.input, (e.input.state & 1) as i32);
                            match sym {
                                0xff52 | 0xff54 if app.field == Some(input::Field::Command) => {
                                    app.navigate_command(sym == 0xff54)
                                }
                                0xff0d => app.type_char('\r'),
                                0xff08 => app.type_char('\u{8}'),
                                0xff1b => app.type_char('\u{1b}'),
                                32..=126 => app.type_char(sym as u8 as char),
                                _ => (),
                            }
                            continue;
                        }
                        use Action::*;
                        let key = XLookupKeysym(&mut e.input, 0);
                        if app.view_key(if key == 0xff1b { 27 } else { key as u32 }, ctrl) {
                            continue;
                        }
                        let vk = match key {
                            0xff51..=0xff54 => 37 + (key - 0xff51) as u32,
                            0xff55 => 33,
                            0xff56 => 34,
                            97..=122 => key as u32 - 32,
                            _ => 0,
                        };
                        if !ctrl && app.shortcut(vk, e.input.state & 1 != 0) {
                            continue;
                        }
                        match key {
                            112 if ctrl => app.open_commands(),
                            102 if app.runtime.is_some() => {
                                app.runtime.as_mut().unwrap().interact()
                            }
                            104 if app.standalone => {
                                if let Some(r) = app.runtime.as_mut().and_then(|rt| rt.street_mut())
                                {
                                    r.hud = !r.hud;
                                }
                            }
                            32 if app.runtime.is_some() => app.act(Pause),
                            99 if app.runtime.is_some() => app.runtime.as_mut().unwrap().recover(),
                            114 if app.runtime.is_some() => app.act(Restart),
                            121 if ctrl => app.act(Redo),
                            100 if ctrl => app.act(Duplicate),
                            114 if ctrl => app.act(Refresh),
                            0xff1b if app.inspect.is_some() => app.act(ClosePreview),
                            0xff1b if app.standalone => break 'frames,
                            115 if ctrl => app.act(Save),
                            122 if ctrl => app.act(Undo),
                            102 => app.act(Focus),
                            65535 => app.act(Delete),
                            0xffc2 if e.input.state & 1 != 0 && app.runtime.is_none() => {
                                app.act(PlayHere)
                            }
                            0xffc2 => app.act(Play),
                            0xffc8 if app.runtime.is_none() => app.act(Immersive),
                            0xff1b if app.runtime.is_some() => app.act(Play),
                            _ => (),
                        }
                        confirm = false;
                    }
                    4 => {
                        let b = e.input;
                        match b.detail {
                            1 => app.pointer_down(
                                b.x,
                                b.y,
                                b.state & 4 != 0,
                                b.state & 1 != 0,
                                b.state & 8 != 0,
                            ),
                            3 => app.right_press(b.x, b.y),
                            4 | 5 => {
                                app.pointer = (b.x, b.y);
                                app.wheel(b.x, b.detail == 4)
                            }
                            _ => (),
                        }
                        confirm = false;
                    }
                    5 => {
                        if e.input.detail == 1 {
                            app.finish_region(e.input.x, e.input.y);
                        }
                        if e.input.detail == 3 {
                            app.fly.anchor = None;
                        }
                        app.end_resize();
                        app.drag = None;
                    }
                    6 => {
                        app.pointer = (e.input.x, e.input.y);
                        app.look(e.input.x, e.input.y);
                        if e.input.state & 256 != 0 {
                            app.motion(e.input.x, e.input.y, e.input.state & 1 != 0)
                        }
                    }
                    9 => focused = true,
                    10 => {
                        focused = false;
                        app.board.cancel();
                        app.region = None;
                        app.fly.anchor = None;
                        app.end_resize();
                        app.drag = None;
                    }
                    22 => {
                        let size = e.size;
                        let next = (size.width.max(1) as u32, size.height.max(1) as u32);
                        if next != (w, h) {
                            (w, h) = next;
                            XFreePixmap(d, buf);
                            buf = XCreatePixmap(d, win, w, h, depth);
                        }
                    }
                    33 if e.client.message == protocols
                        && e.client.format == 32
                        && e.client.data[0] == close =>
                    {
                        if confirm || !(app.dirty || app.other_dirty()) {
                            break 'frames;
                        }
                        confirm = true;
                        app.status = "Erneut schliessen zum Verwerfen".into();
                    }
                    _ => (),
                }
            }
            if focused {
                let mut keys = [0u8; 32];
                XQueryKeymap(d, keys.as_mut_ptr());
                let down = |sym: Id| {
                    let i = XKeysymToKeycode(d, sym) as usize;
                    keys[i / 8] & (1 << (i % 8)) != 0
                };
                if let Some((x, y)) = app.wrap_pointer() {
                    XWarpPointer(d, 0, win, 0, 0, 0, 0, x, y);
                }
                app.tick(
                    |k| {
                        (if k == 16 {
                            down(0xffe1) || down(0xffe2)
                        } else {
                            if (37..=40).contains(&k) {
                                down(0xff51 + (k - 37) as Id)
                            } else {
                                down(k.to_ascii_lowercase() as Id)
                            }
                        }) as u8 as f64
                    },
                    down(0xffe3) || down(0xffe4),
                );
            }
            let period = if focused {
                app.frame_period()
            } else {
                std::time::Duration::from_millis(80)
            };
            app.draw(Canvas(d, buf, gc), w as i32, h as i32);
            XCopyArea(d, buf, win, gc, 0, 0, w, h, 0, 0);
            XFlush(d);
            if smoke {
                frames += 1;
                if frames == 1 && !app.standalone {
                    app.act(Action::Play)
                }
                if frames >= 3 {
                    assert!(app.runtime.is_some() && !app.frame.rgb.is_empty());
                    break;
                }
            }
            std::thread::sleep(period.saturating_sub(start.elapsed()));
        }
        XFreePixmap(d, buf);
        XFreeGC(d, gc);
        XCloseDisplay(d);
    }
}
