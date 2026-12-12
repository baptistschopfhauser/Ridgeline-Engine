//! Windows session tools. Window creation and destruction happen outside APP borrows.
use super::*;

pub(super) struct Tools {
    hwnd: HWND,
    last: Instant,
}
impl Default for Tools {
    fn default() -> Self {
        Self {
            hwnd: null_mut(),
            last: Instant::now(),
        }
    }
}
fn clamp(bounds: [i32; 4], area: RECT) -> [i32; 4] {
    let [x, y, w, h] = bounds;
    let w = w.clamp(370, (area.right - area.left).max(370));
    let h = h.clamp(180, (area.bottom - area.top).max(180));
    [
        x.clamp(area.left, (area.right - w).max(area.left)),
        y.clamp(area.top, (area.bottom - h).max(area.top)),
        w,
        h,
    ]
}
impl Tools {
    pub(super) fn sync(&mut self, owner: HWND) {
        let open = APP.with_borrow(|a| !a.standalone && a.layout.detached);
        unsafe {
            if !open {
                if !self.hwnd.is_null() {
                    DestroyWindow(self.hwnd);
                    self.hwnd = null_mut();
                }
                return;
            }
            if self.hwnd.is_null() {
                let instance = GetModuleHandleW(null());
                let class = w!("RidgelineSessionTools");
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(panel),
                    hInstance: instance,
                    lpszClassName: class,
                    hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                    ..Default::default()
                });
                let mut area = RECT::default();
                GetWindowRect(owner, &mut area);
                let mut bounds = APP.with_borrow(|a| a.layout.bounds).unwrap_or([
                    area.left + 50,
                    area.top + 100,
                    580,
                    310,
                ]);
                let monitor = MonitorFromPoint(
                    POINT {
                        x: bounds[0],
                        y: bounds[1],
                    },
                    MONITOR_DEFAULTTONEAREST,
                );
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut info) != 0 {
                    bounds = clamp(bounds, info.rcWork);
                }
                let [x, y, w, h] = bounds;
                self.hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class,
                    w!("Ridgeline   /   Session"),
                    WS_OVERLAPPEDWINDOW,
                    x,
                    y,
                    w,
                    h,
                    owner,
                    null_mut(),
                    instance,
                    null(),
                );
                if self.hwnd.is_null() {
                    APP.with_borrow_mut(|a| {
                        a.layout.detached = false;
                        a.browser = true;
                        a.status = "Cannot open session window".into();
                    });
                    return;
                }
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            if self.last.elapsed().as_millis() >= 150 {
                InvalidateRect(self.hwnd, null(), 0);
                self.last = Instant::now();
            }
        }
    }
    pub(super) fn verify(&mut self, owner: HWND) {
        APP.with_borrow_mut(|a| a.act(Action::Detach));
        self.sync(owner);
        assert!(!self.hwnd.is_null());
        unsafe {
            SendMessageW(self.hwnd, WM_PAINT, 0, 0);
            SendMessageW(self.hwnd, WM_LBUTTONDOWN, 0, (20 << 16) | 150);
            assert_eq!(APP.with_borrow(|a| a.layout.dock), 2);
            SendMessageW(self.hwnd, WM_EXITSIZEMOVE, 0, 0);
            assert!(APP.with_borrow(|a| a.layout.bounds.is_some()));
            SendMessageW(self.hwnd, WM_CLOSE, 0, 0);
        }
        self.sync(owner);
        assert!(self.hwnd.is_null());
    }
}

unsafe extern "system" fn panel(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_EXITSIZEMOVE => {
                let mut r = RECT::default();
                if GetWindowRect(hwnd, &mut r) != 0 && IsIconic(hwnd) == 0 && IsZoomed(hwnd) == 0 {
                    APP.with_borrow_mut(|a| {
                        a.layout.bounds = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]);
                        a.layout.persist();
                    });
                }
            }
            WM_CLOSE | WM_LBUTTONDOWN => {
                let x = lp as i16 as i32;
                let y = (lp >> 16) as i16 as i32;
                APP.with_borrow_mut(|a| {
                    if msg == WM_CLOSE || ((8..38).contains(&y) && (238..336).contains(&x)) {
                        a.layout.detached = false;
                        a.browser = true;
                        a.levels.show = false;
                        a.layout.persist();
                    } else if (8..38).contains(&y) && (12..230).contains(&x) {
                        a.layout.dock = if x < 120 { 1 } else { 2 };
                        a.layout.persist();
                    } else if y >= 52
                        && a.layout.dock == 2
                        && a.runtime.is_none()
                        && a.field.is_none()
                    {
                        let n = a.history.len() + a.redo.len();
                        let offset = ((y - 52) / 24) as usize;
                        if offset <= n {
                            a.act(Action::Revision(n - offset));
                        }
                    }
                });
                InvalidateRect(hwnd, null(), 0);
                let owner = GetWindow(hwnd, GW_OWNER);
                if !owner.is_null() {
                    InvalidateRect(owner, null(), 0);
                }
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut r = RECT::default();
                GetClientRect(hwnd, &mut r);
                let g = Canvas(dc);
                g.fill(r, 0x191b21);
                SetBkMode(dc, TRANSPARENT as i32);
                let old = SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
                APP.with_borrow(|a| {
                    let timeline = a.layout.dock == 2;
                    for (i, label) in ["Console", "Timeline", "Dock"].iter().enumerate() {
                        let x = 12 + i as i32 * 113;
                        g.fill(
                            RECT {
                                left: x,
                                top: 8,
                                right: x + 100,
                                bottom: 38,
                            },
                            if i == usize::from(timeline) {
                                0x624625
                            } else {
                                0x30343e
                            },
                        );
                        g.ink(0xe4e8f0);
                        g.label(x + 13, 16, label);
                    }
                    let n = a.history.len() + a.redo.len();
                    for i in 0..((r.bottom - 52) / 24).max(0) as usize {
                        let y = 52 + i as i32 * 24;
                        if timeline {
                            if i > n {
                                break;
                            }
                            g.ink(if n - i == a.history.len() {
                                0xffbe64
                            } else {
                                0xd5d9e0
                            });
                            g.label(
                                18,
                                y,
                                &format!(
                                    "Scene {}    /    Revision {:02}    {}",
                                    if a.second { "B" } else { "A" },
                                    n - i,
                                    if n - i == a.history.len() {
                                        "Current"
                                    } else {
                                        ""
                                    }
                                ),
                            );
                        } else if let Some(line) = a.messages.iter().rev().nth(i) {
                            g.ink(0xd5d9e0);
                            g.label(18, y, line);
                        } else {
                            break;
                        }
                    }
                });
                SelectObject(dc, old);
                EndPaint(hwnd, &ps);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}
#[test]
fn disconnected_display() {
    let area = RECT {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 720,
    };
    assert_eq!(clamp([-2000, 1100, 640, 420], area), [0, 300, 640, 420]);
    assert_eq!(clamp([3000, -50, 5000, 900], area), [0, 0, 1280, 720]);
}
