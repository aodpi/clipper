//! "Clip saved" notification: a small always-on-top toast that slides in at
//! the top-right corner of the monitor you're playing on, then fades out.
//!
//! It's a plain Win32 window on its own thread, so it never takes focus from
//! the game, ignores the mouse (clicks go through it), has no taskbar button,
//! and shows even while the Flutter window is hidden or minimized.

use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

// Layout, in pixels at 100% scaling.
const WIDTH: i32 = 340;
const HEIGHT: i32 = 72;
const MARGIN: i32 = 24; // gap from the screen's top and right edges
const SLIDE: i32 = 28; // how far it slides in from the right
const RADIUS: i32 = 14;

// Timing, in seconds.
const FADE_IN: f32 = 0.18;
const HOLD: f32 = 2.6;
const FADE_OUT: f32 = 0.3;

const WM_SHOW_TOAST: u32 = WM_APP + 1;
const TIMER_ID: usize = 1;

struct Toast {
    title: String,
    subtitle: String,
    is_error: bool,
    started: Option<Instant>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f32,
}

static TOAST: Mutex<Toast> = Mutex::new(Toast {
    title: String::new(),
    subtitle: String::new(),
    is_error: false,
    started: None,
    x: 0,
    y: 0,
    w: WIDTH,
    h: HEIGHT,
    scale: 1.0,
});

/// The toast window's handle (as usize, since raw handles aren't Sync).
static WINDOW: OnceLock<Option<usize>> = OnceLock::new();

/// Shows (or restarts) the toast. Safe to call from any thread.
pub fn show(title: &str, subtitle: &str, is_error: bool) {
    {
        let mut toast = TOAST.lock().unwrap();
        toast.title = title.to_string();
        toast.subtitle = subtitle.to_string();
        toast.is_error = is_error;
    }
    if let Some(hwnd) = window() {
        unsafe { PostMessageW(hwnd, WM_SHOW_TOAST, 0, 0) };
    }
}

fn window() -> Option<HWND> {
    WINDOW
        .get_or_init(|| {
            let (tx, rx) = mpsc::channel();
            std::thread::Builder::new()
                .name("clipper-toast".into())
                .spawn(move || unsafe { run_window(tx) })
                .ok()?;
            rx.recv().ok().flatten()
        })
        .map(|h| h as HWND)
}

/// Creates the window and pumps its messages for the life of the app.
unsafe fn run_window(tx: mpsc::Sender<Option<usize>>) {
    let class = wide("ClipperToast");
    let instance = GetModuleHandleW(null());

    let mut wc: WNDCLASSEXW = zeroed();
    wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
    wc.lpfnWndProc = Some(wnd_proc);
    wc.hInstance = instance;
    wc.lpszClassName = class.as_ptr();
    RegisterClassExW(&wc);

    let hwnd = CreateWindowExW(
        // On top of everything, fadeable, click-through, no taskbar button,
        // never activated (so the game keeps focus).
        WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class.as_ptr(),
        class.as_ptr(),
        WS_POPUP,
        0,
        0,
        WIDTH,
        HEIGHT,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        let _ = tx.send(None);
        return;
    }
    let _ = tx.send(Some(hwnd as usize));

    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SHOW_TOAST => {
            begin(hwnd);
            0
        }
        WM_TIMER if wparam == TIMER_ID => {
            animate(hwnd);
            0
        }
        WM_PAINT => {
            paint(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Positions the toast on the monitor with the focused window (the game).
unsafe fn begin(hwnd: HWND) {
    let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(monitor, &mut info);

    let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
    let scale = if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) == 0 {
        dpi_x as f32 / 96.0
    } else {
        1.0
    };
    let px = |v: i32| (v as f32 * scale).round() as i32;

    let (w, h) = (px(WIDTH), px(HEIGHT));
    let x = info.rcMonitor.right - w - px(MARGIN);
    let y = info.rcMonitor.top + px(MARGIN);
    {
        let mut toast = TOAST.lock().unwrap();
        toast.started = Some(Instant::now());
        (toast.x, toast.y, toast.w, toast.h, toast.scale) = (x, y, w, h, scale);
    }

    // Rounded corners. Windows owns the region after SetWindowRgn.
    let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, px(RADIUS * 2), px(RADIUS * 2));
    SetWindowRgn(hwnd, region, 0);
    SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
    SetWindowPos(hwnd, HWND_TOPMOST, x + px(SLIDE), y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    InvalidateRect(hwnd, null(), 1);
    SetTimer(hwnd, TIMER_ID, 15, None);
}

unsafe fn animate(hwnd: HWND) {
    let (started, x, y, scale) = {
        let toast = TOAST.lock().unwrap();
        (toast.started, toast.x, toast.y, toast.scale)
    };
    let Some(started) = started else { return };
    let t = started.elapsed().as_secs_f32();

    let (opacity, slide) = if t < FADE_IN {
        let p = 1.0 - (1.0 - t / FADE_IN).powi(3); // ease-out
        (p, 1.0 - p)
    } else if t < FADE_IN + HOLD {
        (1.0, 0.0)
    } else if t < FADE_IN + HOLD + FADE_OUT {
        (1.0 - (t - FADE_IN - HOLD) / FADE_OUT, 0.0)
    } else {
        KillTimer(hwnd, TIMER_ID);
        ShowWindow(hwnd, SW_HIDE);
        TOAST.lock().unwrap().started = None;
        return;
    };

    SetLayeredWindowAttributes(hwnd, 0, (opacity * 245.0) as u8, LWA_ALPHA);
    let offset = (SLIDE as f32 * scale * slide).round() as i32;
    // Re-asserting HWND_TOPMOST each frame keeps it above games that also
    // push themselves to the top.
    SetWindowPos(hwnd, HWND_TOPMOST, x + offset, y, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW);
}

unsafe fn paint(hwnd: HWND) {
    let (title, subtitle, is_error, w, h, scale) = {
        let toast = TOAST.lock().unwrap();
        (toast.title.clone(), toast.subtitle.clone(), toast.is_error, toast.w, toast.h, toast.scale)
    };
    let px = |v: i32| (v as f32 * scale).round() as i32;

    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);

    // Background
    let background = CreateSolidBrush(rgb(0x1C, 0x20, 0x28));
    FillRect(hdc, &RECT { left: 0, top: 0, right: w, bottom: h }, background);
    DeleteObject(background);

    // Icon disc: blue for saved, orange for errors
    let accent = if is_error { rgb(0xE8, 0x83, 0x3A) } else { rgb(0x2F, 0x6B, 0xFF) };
    let disc = CreateSolidBrush(accent);
    let old_brush = SelectObject(hdc, disc);
    let old_pen = SelectObject(hdc, GetStockObject(NULL_PEN));
    let d = px(36);
    let (ix, iy) = (px(18), (h - d) / 2);
    Ellipse(hdc, ix, iy, ix + d, iy + d);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(disc);

    SetBkMode(hdc, TRANSPARENT.try_into().unwrap());

    // Icon glyph (Segoe MDL2 Assets ships with Windows 10 and 11)
    let icon_font = font(px(16), false, "Segoe MDL2 Assets");
    let old_font = SelectObject(hdc, icon_font);
    SetTextColor(hdc, rgb(0xFF, 0xFF, 0xFF));
    let glyph = if is_error { "\u{E7BA}" } else { "\u{E73E}" }; // warning / check mark
    draw_text(hdc, glyph, RECT { left: ix, top: iy, right: ix + d, bottom: iy + d },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    // Title and subtitle
    let text_left = ix + d + px(14);
    let text_right = w - px(16);
    let title_font = font(px(15), true, "Segoe UI");
    SelectObject(hdc, title_font);
    draw_text(hdc, &title, RECT { left: text_left, top: px(15), right: text_right, bottom: px(37) },
        DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

    let subtitle_font = font(px(13), false, "Segoe UI");
    SelectObject(hdc, subtitle_font);
    SetTextColor(hdc, rgb(0xA9, 0xB0, 0xBD));
    draw_text(hdc, &subtitle, RECT { left: text_left, top: px(38), right: text_right, bottom: px(58) },
        DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

    SelectObject(hdc, old_font);
    DeleteObject(icon_font);
    DeleteObject(title_font);
    DeleteObject(subtitle_font);
    EndPaint(hwnd, &ps);
}

// ---- helpers ---------------------------------------------------------------

unsafe fn font(height: i32, bold: bool, face: &str) -> HFONT {
    let face = wide(face);
    CreateFontW(
        -height,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET.into(),
        OUT_DEFAULT_PRECIS.into(),
        CLIP_DEFAULT_PRECIS.into(),
        CLEARTYPE_QUALITY.into(),
        0,
        face.as_ptr(),
    )
}

unsafe fn draw_text(hdc: HDC, text: &str, mut rect: RECT, format: DRAW_TEXT_FORMAT) {
    let mut buf: Vec<u16> = text.encode_utf16().collect();
    DrawTextW(hdc, buf.as_mut_ptr(), buf.len() as i32, &mut rect, format);
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
