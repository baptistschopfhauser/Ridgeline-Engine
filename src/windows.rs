use super::*;
#[path = "dock_window.rs"]
mod dock_window;
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
pub(super) struct Canvas(HDC);
pub(super) use windows_sys::Win32::Foundation::RECT as Rect;
impl Canvas {
    pub(super) fn image(&self, x: i32, y: i32, w: usize, h: usize, pixels: &[u32]) {
        assert_eq!(pixels.len(), w * h);
        unsafe {
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w as i32;
            info.bmiHeader.biHeight = -(h as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            SetDIBitsToDevice(
                self.0,
                x,
                y,
                w as u32,
                h as u32,
                0,
                0,
                0,
                h as u32,
                pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
            );
        }
    }
    pub(super) fn ink(&self, c: u32) {
        unsafe {
            SetTextColor(self.0, c.swap_bytes() >> 8);
        }
    }
    pub(super) fn fill(&self, r: RECT, color: u32) {
        unsafe {
            SetDCBrushColor(self.0, color.swap_bytes() >> 8);
            FillRect(self.0, &r, GetStockObject(DC_BRUSH));
        }
    }
    pub(super) fn measure(&self, t: &str) -> i32 {
        let v: Vec<_> = t.encode_utf16().collect();
        let mut size = windows_sys::Win32::Foundation::SIZE::default();
        unsafe {
            GetTextExtentPoint32W(self.0, v.as_ptr(), v.len() as i32, &mut size);
        }
        size.cx
    }
    pub(super) fn strong(&self, x: i32, y: i32, color: u32, t: &str) {
        unsafe {
            let font = CreateFontW(-16, 0, 0, 0, 650, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
            let old = SelectObject(self.0, font);
            self.ink(color);
            self.label(x, y, t);
            SelectObject(self.0, old);
            DeleteObject(font);
        }
    }
    pub(super) fn label(&self, x: i32, y: i32, t: &str) {
        let v: Vec<_> = t.encode_utf16().collect();
        unsafe {
            TextOutW(self.0, x, y, v.as_ptr(), v.len() as i32);
        }
    }
}
thread_local! {static APP:RefCell<Studio>=RefCell::new(Studio::new(Scene::default()));}
// Reuse the full-window bitmap between paints. It is selected only
// during WM_PAINT and detached before any resize or destruction.
thread_local! {static BACK:RefCell<(HBITMAP,i32,i32)>=const{RefCell::new((null_mut(),0,0))};}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CLOSE if APP.with_borrow(|a| a.dirty || a.other_dirty()) => {
                if MessageBoxW(
                    hwnd,
                    w!("Ungespeicherte Änderungen verwerfen?"),
                    w!("Ridgeline Engine"),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    DestroyWindow(hwnd);
                }
            }
            WM_DROPFILES => {
                use std::os::windows::ffi::OsStringExt;
                use windows_sys::Win32::UI::Shell::{DragFinish, DragQueryFileW};
                let handle = wp as *mut std::ffi::c_void;
                let mut paths = Vec::new();
                for i in 0..DragQueryFileW(handle, u32::MAX, null_mut(), 0).min(128) {
                    let mut buf = vec![0u16; DragQueryFileW(handle, i, null_mut(), 0) as usize + 1];
                    let n = DragQueryFileW(handle, i, buf.as_mut_ptr(), buf.len() as u32) as usize;
                    paths.push(std::path::PathBuf::from(std::ffi::OsString::from_wide(
                        &buf[..n],
                    )));
                }
                DragFinish(handle);
                queue_import(paths);
            }
            WM_APP => pick_files(hwnd),
            WM_DESTROY => {
                BACK.with_borrow_mut(|b| {
                    if !b.0.is_null() {
                        DeleteObject(b.0);
                        *b = (null_mut(), 0, 0);
                    }
                });
                PostQuitMessage(0)
            }
            WM_CHAR => APP.with_borrow_mut(|app| {
                if let Some(c) = char::from_u32(wp as u32) {
                    app.type_char(c)
                }
            }),
            WM_MOUSEMOVE => APP.with_borrow_mut(|app| {
                app.pointer = (lp as i16 as i32, (lp >> 16) as i16 as i32);
                if wp & 2 != 0 {
                    app.look(app.pointer.0, app.pointer.1);
                } else if wp & 1 != 0 {
                    app.motion(lp as i16 as i32, (lp >> 16) as i16 as i32, wp & 4 != 0)
                } else {
                    app.end_resize();
                    app.drag = None
                }
            }),
            WM_RBUTTONUP | WM_KILLFOCUS => APP.with_borrow_mut(|app| {
                app.fly.anchor = None;
                app.board.cancel();
                app.region = None;
                app.end_resize();
                app.drag = None;
            }),
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                APP.with_borrow_mut(|app| {
                    if msg == WM_LBUTTONUP {
                        app.finish_region(lp as i16 as i32, (lp >> 16) as i16 as i32)
                    } else {
                        app.board.cancel();
                        app.region = None;
                    }
                });
                if msg == WM_LBUTTONUP && GetCapture() == hwnd {
                    ReleaseCapture();
                }
                APP.with_borrow_mut(|app| {
                    app.end_resize();
                    app.drag = None
                });
            }
            WM_KEYDOWN => APP.with_borrow_mut(|app| {
                if app.field.is_some() {
                    if app.field == Some(input::Field::Command) && matches!(wp, 38 | 40) {
                        app.navigate_command(wp == 40);
                    }
                    return;
                }
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                use Action::*;
                if app.view_key(wp as u32, ctrl) {
                    return;
                }
                if !ctrl
                    && (lp & (1 << 30) == 0 || (33..=40).contains(&wp))
                    && app.shortcut(wp as u32, GetKeyState(VK_SHIFT as i32) < 0)
                {
                    return;
                }
                if lp & (1 << 30) == 0 {
                    match wp as u32 {
                        80 if ctrl => app.open_commands(),
                        73 if ctrl && !app.standalone && app.runtime.is_none() => {
                            PostMessageW(hwnd, WM_APP, 0, 0);
                        }
                        70 if app.runtime.is_some() => app.runtime.as_mut().unwrap().interact(),
                        72 if app.standalone => {
                            if let Some(r) = app.runtime.as_mut().and_then(|rt| rt.street_mut()) {
                                r.hud = !r.hud;
                            }
                        }
                        32 if app.runtime.is_some() => app.act(Pause),
                        67 if app.runtime.is_some() => app.runtime.as_mut().unwrap().recover(),
                        82 if app.runtime.is_some() => app.act(Restart),
                        89 if ctrl => app.act(Redo),
                        68 if ctrl => app.act(Duplicate),
                        82 if ctrl => app.act(Refresh),
                        27 if app.inspect.is_some() => app.act(ClosePreview),
                        27 if app.standalone => {
                            PostMessageW(hwnd, WM_CLOSE, 0, 0);
                        }
                        83 if ctrl => app.act(Save),
                        90 if ctrl => app.act(Undo),
                        70 => app.act(Focus),
                        46 => app.act(Delete),
                        116 if GetKeyState(VK_SHIFT as i32) < 0 && app.runtime.is_none() => {
                            app.act(PlayHere)
                        }
                        116 => app.act(Play),
                        119 => app.act(RendererSwitch),
                        122 if app.runtime.is_none() => app.act(Immersive),
                        27 if app.runtime.is_some() => app.act(Play),
                        _ => (),
                    }
                }
            }),
            WM_RBUTTONDOWN => APP
                .with_borrow_mut(|app| app.right_press(lp as i16 as i32, (lp >> 16) as i16 as i32)),
            WM_LBUTTONDOWN => {
                APP.with_borrow_mut(|app| {
                    let p = POINT {
                        x: lp as i16 as i32,
                        y: (lp >> 16) as i16 as i32,
                    };
                    app.pointer_down(p.x, p.y, wp & 8 != 0, wp & 4 != 0, GetKeyState(18) < 0);
                    if std::mem::take(&mut app.request_import) {
                        PostMessageW(hwnd, WM_APP, 0, 0);
                    }
                });
                if APP.with_borrow(|a| {
                    a.layout.active.is_some()
                        || a.layout.right_drag
                        || a.drag.is_some()
                        || a.region.is_some()
                        || a.board.open
                }) {
                    SetCapture(hwnd);
                }
            }
            WM_MOUSEWHEEL => APP.with_borrow_mut(|app| {
                let mut p = POINT {
                    x: lp as i16 as i32,
                    y: (lp >> 16) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut p);
                let up = (wp >> 16) as i16 > 0;
                app.pointer = (p.x, p.y);
                app.wheel(p.x, up);
            }),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut r = RECT::default();
                GetClientRect(hwnd, &mut r);
                let (w, h) = (r.right, r.bottom);
                if w <= 0 || h <= 0 || IsIconic(hwnd) != 0 {
                    EndPaint(hwnd, &ps);
                    return 0;
                }
                let mem = CreateCompatibleDC(dc);
                let bmp = BACK.with_borrow_mut(|b| {
                    if b.0.is_null() || (b.1, b.2) != (w, h) {
                        if !b.0.is_null() {
                            DeleteObject(b.0);
                        }
                        *b = (CreateCompatibleBitmap(dc, w, h), w, h);
                    }
                    b.0
                });
                let old = SelectObject(mem, bmp);
                SelectObject(mem, GetStockObject(DC_BRUSH));
                SelectObject(mem, GetStockObject(DC_PEN));
                let font = CreateFontW(-14, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
                let prev = SelectObject(mem, font);
                SetBkMode(mem, TRANSPARENT as i32);
                SetTextColor(mem, 0xfaf5ef);
                APP.with_borrow_mut(|app| app.draw(Canvas(mem), w, h));
                BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
                SelectObject(mem, prev);
                DeleteObject(font);
                SelectObject(mem, old);
                DeleteDC(mem);
                EndPaint(hwnd, &ps);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}
pub(super) fn run() {
    run_window();
    // Release the driver before Windows begins thread-local teardown under loader lock.
    APP.with_borrow_mut(|app| app.frame.set_gpu(false));
}

fn run_window() {
    let mut scene = initial_scene();
    if scene.is_err()
        && !cfg!(test)
        && !launch::smoke()
        && !Path::new("player.mode").exists()
        && load("project-data/scene.json.bak").is_ok()
    {
        let choice = unsafe {
            MessageBoxW(
                null_mut(),
                w!(
                    "Szene fehlt oder ist unlesbar. Letzte Sicherung wiederherstellen? Eine defekte Datei bleibt als .damaged erhalten."
                ),
                w!("Ridgeline Engine"),
                MB_YESNO | MB_DEFBUTTON2,
            )
        };
        if choice != IDYES {
            return;
        }
        scene = recovery::restore(PATH);
        if scene.is_err() {
            unsafe {
                MessageBoxW(
                    null_mut(),
                    w!(
                        "Wiederherstellung fehlgeschlagen. Bitte Schreibrechte und Speicherplatz pruefen."
                    ),
                    w!("Ridgeline Engine"),
                    MB_ICONERROR,
                );
            }
            return;
        }
    }
    if launch::smoke()
        && scene.as_ref().is_err_and(|e| {
            e.kind() != io::ErrorKind::NotFound || Path::new("player.mode").exists()
        })
    {
        std::process::exit(1);
    }
    match scene {
        Ok(s) => APP.with_borrow_mut(|app| {
            app.scene = s;
            if app.standalone {
                app.play_spawn = app.scene.game.spawn;
                app.runtime = Some(Runtime::new(&app.scene))
            }
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(_) => {
            unsafe {
                MessageBoxW(
                    null_mut(),
                    w!("project-data/scene.json kann nicht geladen werden."),
                    w!("Ridgeline"),
                    MB_ICONERROR,
                );
            }
            return;
        }
    }
    unsafe {
        let class = w!("OpenWorldStudio");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class,
            if APP.with_borrow(|a| a.standalone && a.scene.game.courier) {
                w!("Neon Courier   /   Meridian Bay")
            } else {
                w!("Ridgeline Engine   /   Studio")
            },
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1320,
            850,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        if cfg!(test) || launch::smoke() {
            SendMessageW(hwnd, WM_PAINT, 0, 0);
            if std::env::var_os("RIDGELINE_WINDOW_CHECK").is_some() && !cfg!(test) {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                for (width, height) in [(1280, 800), (960, 600), (1440, 900)] {
                    assert_ne!(
                        SetWindowPos(
                            hwnd,
                            null_mut(),
                            0,
                            0,
                            width,
                            height,
                            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
                        ),
                        0
                    );
                    SendMessageW(hwnd, WM_PAINT, 0, 0);
                    assert!(APP.with_borrow(|a| !a.frame.rgb.is_empty()));
                }
                if !APP.with_borrow(|a| a.standalone) {
                    let mut tools = dock_window::Tools::default();
                    tools.verify(hwnd);
                }
                ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
                assert_ne!(IsIconic(hwnd), 0);
                SendMessageW(hwnd, WM_PAINT, 0, 0);
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                assert_eq!(IsIconic(hwnd), 0);
            }
            SendMessageW(hwnd, WM_KEYDOWN, 116, 0);
            SendMessageW(hwnd, WM_PAINT, 0, 0);
            assert!(APP.with_borrow(|a| a.runtime.is_some() && !a.frame.rgb.is_empty()));
            if std::env::var_os("RIDGELINE_REQUIRE_GPU").is_some()
                && std::env::args_os().any(|a| a == "--gpu")
            {
                assert!(APP.with_borrow(|a| a.frame.gpu_active()));
            }
            if !APP.with_borrow(|a| a.standalone) {
                SendMessageW(hwnd, WM_KEYDOWN, 27, 0);
                assert!(APP.with_borrow(|a| a.runtime.is_none()));
            }
            DestroyWindow(hwnd);
            return;
        }
        if !APP.with_borrow(|a| a.standalone) {
            windows_sys::Win32::UI::Shell::DragAcceptFiles(hwnd, 1);
        }
        ShowWindow(hwnd, SW_SHOW);
        let mut tools = dock_window::Tools::default();
        let mut msg = MSG::default();
        let mut next = Instant::now();
        loop {
            // Bound message handling so continuous pointer traffic cannot starve the renderer.
            for _ in 0..128 {
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if msg.message == WM_QUIT {
                    return;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if IsWindow(hwnd) == 0 {
                return;
            }
            tools.sync(hwnd);
            if GetForegroundWindow() != hwnd || IsIconic(hwnd) != 0 {
                MsgWaitForMultipleObjectsEx(0, null(), 250, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                next = Instant::now();
                continue;
            }
            let now = Instant::now();
            if now < next {
                std::thread::sleep(next - now);
                continue;
            }
            APP.with_borrow_mut(|app| {
                if GetAsyncKeyState(VK_RBUTTON as i32) >= 0 {
                    app.fly.anchor = None;
                } else if let Some((x, y)) = app.wrap_pointer() {
                    let mut p = POINT { x, y };
                    if ClientToScreen(hwnd, &mut p) != 0 {
                        SetCursorPos(p.x, p.y);
                    }
                }
                app.tick(
                    |k| (GetAsyncKeyState(k as i32) < 0) as i32 as f64,
                    GetKeyState(VK_CONTROL as i32) < 0,
                )
            });

            next = now + APP.with_borrow(Studio::frame_period);
            InvalidateRect(hwnd, null(), 0);
            UpdateWindow(hwnd);
        }
    }
}
#[test]
#[ignore = "manual editor snapshot"]
fn editor_snapshot() {
    let root = Path::new("target/snapshot/assets");
    starter::seed(root).unwrap();
    let mut app = Studio::new(Scene::default());
    app.lib = Library::scan(root);
    assert_eq!(app.lib.items.len(), 6);
    app.act(Action::Demo);
    app.act(Action::MaterialTab(true));
    let (w, h) = (1320, 800);
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = 40;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut data = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
        assert!(!data.is_null());
        let old = SelectObject(dc, bmp);
        let font = CreateFontW(-14, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
        let prev = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        for (i, tool) in [Tool::Move, Tool::Scale, Tool::Rotate]
            .into_iter()
            .enumerate()
        {
            app.act(Action::Choose(tool));
            app.draw(Canvas(dc), w, h);
            GdiFlush();
            let buf = std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize);
            fs::write(format!("target/view{i}.bgra"), buf).unwrap();
        }
        GdiFlush();
        let buf = std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize);
        fs::write("target/editor.bgra", buf).unwrap();
        for width in [
            920, 974, 975, 1079, 1080, 1145, 1146, 1197, 1198, 1239, 1280, 1320,
        ] {
            let height = if width == 920 { 580 } else { 800 };
            app.draw(Canvas(dc), width, height);
            let toolbar: Vec<_> = app.buttons.iter().filter(|(r, _)| r.top < 50).collect();
            for (i, (r, _)) in toolbar.iter().enumerate() {
                assert!(r.left >= 0 && r.right <= width);
                for (other, _) in &toolbar[i + 1..] {
                    assert!(
                        r.right <= other.left || other.right <= r.left,
                        "toolbar overlap at {width}"
                    );
                }
            }
            if width == 920 {
                GdiFlush();
                fs::write(
                    "target/compact.bgra",
                    std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
                )
                .unwrap();
            }
        }
        let (button, _) = app
            .buttons
            .iter()
            .find(|(_, a)| matches!(a, Action::Planet))
            .unwrap();
        app.click(button.left + 8, button.top + 8);
        assert!(app.planet.is_some());
        for (index, name) in [(3, "planet"), (2, "orbit"), (0, "ground")] {
            app.planet.as_mut().unwrap().preset(index);
            app.planet
                .as_mut()
                .unwrap()
                .refine_for_snapshot((w as usize, h as usize));
            app.draw(Canvas(dc), w, h);
            GdiFlush();
            fs::write(
                format!("target/{name}.bgra"),
                std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
            )
            .unwrap();
        }
        app.click(44, 34);
        assert!(app.planet.is_none());
        app.draw(Canvas(dc), w, h);
        // Compare the actual composited viewport, including the gizmo, not just its buffers.
        let mut check = Studio::new(Scene::default());
        check.lib = Library::scan(root);
        check.frame.set_gpu(true);
        if check.frame.gpu_active() {
            for scene in [Action::Demo, Action::District] {
                check.act(scene);
                check.perf = Default::default();
                for scale in [100, 75, 50] {
                    check.perf.cycle();
                    for tool in [Tool::Move, Tool::Scale, Tool::Rotate] {
                        let mut reference = Vec::new();
                        let mut picks = Vec::new();
                        for gpu in [false, true] {
                            if check.frame.gpu_active() != gpu {
                                check.act(Action::RendererSwitch);
                            }
                            check.act(Action::Choose(tool));
                            check.draw(Canvas(dc), w, h);
                            GdiFlush();
                            assert_eq!(check.frame.gpu_active(), gpu);
                            let (width, height) = check.perf.output;
                            assert_eq!(check.frame.w, width * scale / 100);
                            let all =
                                std::slice::from_raw_parts(data.cast::<u32>(), (w * h) as usize);
                            let mut view = Vec::new();
                            let mut hits = Vec::new();
                            for y in 12..height - 46 {
                                let start =
                                    (y + check.top as usize) * w as usize + check.left as usize;
                                view.extend_from_slice(&all[start..start + width]);
                                if y % 7 == 0 {
                                    for x in (0..width).step_by(7) {
                                        hits.push(check.perf.pick(&check.frame, x, y));
                                    }
                                }
                            }
                            assert!(hits.iter().any(Option::is_some));
                            if gpu {
                                let diff =
                                    view.iter().zip(&reference).filter(|(a, b)| a != b).count();
                                assert!(
                                    diff < view.len() / 100,
                                    "{scale}% compositor differences {diff}"
                                );
                                assert!(
                                    hits.iter().zip(&picks).filter(|(a, b)| a != b).count()
                                        < hits.len() / 200
                                );
                            } else {
                                reference = view;
                                picks = hits;
                            }
                        }
                    }
                }
            }
        }
        app.right_press(600, 400);
        app.look(500, 280);
        app.center = [0., 4., -10.];
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        let pixels = std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize);
        fs::write("target/view3.bgra", pixels).unwrap();
        app.fly.anchor = None;
        app.act(Action::District);
        app.act(Action::RendererSwitch);
        if std::env::var_os("RIDGELINE_REQUIRE_GPU").is_some() {
            assert!(app.frame.gpu_active());
        }
        app.act(Action::Play);
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/view4.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.act(Action::Play);
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/view5.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.act(Action::SceneTab(true));
        app.act(Action::Demo);
        app.act(Action::Add);
        app.act(Action::Dock(2));
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/workspace.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.act(Action::SceneTab(false));
        app.act(Action::Dock(0));
        assert_eq!(app.scene.objects.len(), 260);
        app.act(Action::Courier);
        app.act(Action::Play);
        app.standalone = true;
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/courier.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.standalone = false;
        app.act(Action::Play);
        app.act(Action::Bay);
        app.act(Action::Play);
        app.standalone = true;
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/bay.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.standalone = false;
        app.act(Action::Play);
        app.act(Action::Gallery);
        app.status = "Light gallery   /   Baked lighting".into();
        app.notice = None;
        app.scene.game.live_gi = false;
        app.scene.irradiance = Some(render::gi::bake(&app.scene, &app.lib).unwrap());
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/lighting.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.act(Action::Dock(0));
        app.act(Action::Lab);
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/materials.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.act(Action::Dock(3));
        app.act(Action::GraphEdit(1));
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/graph.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.act(Action::Board);
        app.draw(Canvas(dc), w, h);
        GdiFlush();
        fs::write(
            "target/nodes.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        app.act(Action::Board);
        app.act(Action::Dock(0));
        app.material = false;
        app.act(Action::Home);
        if app.frame.gpu_active() {
            app.act(Action::RendererSwitch);
        }
        app.act(Action::Demo);
        app.stats = true;
        app.perf = performance::Performance::default();
        app.perf.cycle();
        let dst = CreateCompatibleDC(dc);
        let copy = CreateCompatibleBitmap(dc, w, h);
        let saved = SelectObject(dst, copy);
        let mut times = vec![];
        let mut cpu = vec![];
        for i in 0..68 {
            app.angle = 0.3 + (i % 16) as f64 * 0.02;
            app.repaint = true;
            let start = Instant::now();
            app.draw(Canvas(dc), w, h);
            BitBlt(dst, 0, 0, w, h, dc, 0, 0, SRCCOPY);
            GdiFlush();
            if i >= 4 {
                times.push(start.elapsed().as_secs_f32() * 1000.);
                cpu.push(app.ms);
            }
        }
        times.sort_by(f32::total_cmp);
        cpu.sort_by(f32::total_cmp);
        println!(
            "Offscreen 1320x800 editor incl GDI median {:.2} ms p95 {:.2} ms, 3D median {:.2} ms",
            times[32], times[60], cpu[32]
        );
        fs::write(
            "target/live.bgra",
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize),
        )
        .unwrap();
        SelectObject(dst, saved);
        DeleteObject(copy);
        DeleteDC(dst);
        SelectObject(dc, prev);
        DeleteObject(font);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
    }
}
fn queue_import(paths: Vec<std::path::PathBuf>) {
    APP.with_borrow_mut(|app| {
        if app.loading.is_some() {
            app.status = "Busy, retry after refresh".into();
            return;
        }
        app.status = "Importing...".into();
        app.loading = Some(std::thread::spawn(move || {
            let mut errors = vec![];
            for p in paths {
                if let Err(e) = assets::import(&p) {
                    errors.push(format!(
                        "{}: {e}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    ))
                }
            }
            let mut lib = Library::scan(Path::new(assets::ROOT));
            lib.errors.extend(errors);
            lib
        }));
    });
}
fn pick_files(hwnd: HWND) {
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    if APP.with_borrow(|a| a.loading.is_some() || a.standalone) {
        return;
    }
    let mut buf = vec![0u16; 65536];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: w!(
            "Assets\0*.obj;*.fbx;*.glb;*.stl;*.png;*.jpg;*.jpeg;*.bmp;*.tga\0Meshes\0*.obj;*.fbx;*.glb;*.stl\0Textures\0*.png;*.jpg;*.jpeg;*.bmp;*.tga\0"
        ),
        lpstrTitle: w!("Import to Ridgeline"),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_ALLOWMULTISELECT | OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        let code = unsafe { CommDlgExtendedError() };
        if code != 0 {
            APP.with_borrow_mut(|app| app.status = format!("Dialog error {code}"))
        }
        return;
    }
    let mut parts = buf
        .split(|&v| v == 0)
        .take_while(|v| !v.is_empty())
        .map(|v| PathBuf::from(std::ffi::OsString::from_wide(v)));
    let Some(base) = parts.next() else { return };
    let mut paths: Vec<_> = parts.map(|p| base.join(p)).collect();
    if paths.is_empty() {
        paths.push(base)
    }
    queue_import(paths)
}
