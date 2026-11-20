use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WIDTH: i32 = 340;
const HEIGHT: i32 = 72;
const MARGIN: i32 = 24;
const SLIDE: i32 = 28;
const RADIUS: f32 = 10.0;
const ICON: f32 = 36.0;
const SUBTITLE_TOP: i32 = 38;
const BOTTOM_PADDING: i32 = 14;
const SUBTITLE_MAX_LINES: i32 = 4;
const SUBTITLE_FLAGS: DRAW_TEXT_FORMAT =
    DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS | DT_NOPREFIX;

type Rgb = (u8, u8, u8);
const BACKGROUND: Rgb = (0x1C, 0x20, 0x28);
const BORDER: Rgb = (0x34, 0x3A, 0x46);
const ACCENT_OK: Rgb = (0x2F, 0x6B, 0xFF);
const ACCENT_ERROR: Rgb = (0xE8, 0x83, 0x3A);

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
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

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

    let (title, subtitle, is_error) = {
        let toast = TOAST.lock().unwrap();
        (toast.title.clone(), toast.subtitle.clone(), toast.is_error)
    };

    // Grow the toast to fit the wrapped subtitle.
    let w = px(WIDTH);
    let subtitle_h = measure_subtitle(&subtitle, w, scale);
    let h = px(HEIGHT).max(px(SUBTITLE_TOP) + subtitle_h + px(BOTTOM_PADDING));
    let x = info.rcMonitor.right - w - px(MARGIN);
    let y = info.rcMonitor.top + px(MARGIN);
    {
        let mut toast = TOAST.lock().unwrap();
        toast.started = Some(Instant::now());
        (toast.x, toast.y, toast.w, toast.h, toast.scale) = (x, y, w, h, scale);
    }

    let surface = render(w, h, scale, &title, &subtitle, is_error);
    SURFACE.with(|s| *s.borrow_mut() = surface);

    present(hwnd, x + px(SLIDE), y, w, h, 0);
    SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
    SetTimer(hwnd, TIMER_ID, 15, None);
}

unsafe fn animate(hwnd: HWND) {
    let (started, x, y, w, h, scale) = {
        let toast = TOAST.lock().unwrap();
        (toast.started, toast.x, toast.y, toast.w, toast.h, toast.scale)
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

    let offset = (SLIDE as f32 * scale * slide).round() as i32;
    present(hwnd, x + offset, y, w, h, (opacity * 255.0).round() as u8);
    SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

thread_local! {
    static SURFACE: RefCell<Option<Surface>> = const { RefCell::new(None) };
}

/// Moves the toast to (x, y) and shows it at the given overall opacity.
unsafe fn present(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, alpha: u8) {
    SURFACE.with(|s| {
        let Some(surface) = &*s.borrow() else { return };
        let dst = POINT { x, y };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(hwnd, null_mut(), &dst, &size, surface.dc, &src, 0, &blend, ULW_ALPHA);
    });
}

unsafe fn render(w: i32, h: i32, scale: f32, title: &str, subtitle: &str, is_error: bool) -> Option<Surface> {
    let hdc = CreateCompatibleDC(null_mut());
    if hdc.is_null() {
        return None;
    }
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h; // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB as _;
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() || bits.is_null() {
        DeleteDC(hdc);
        return None;
    }
    let old = SelectObject(hdc, bitmap);
    let surface = Surface { dc: hdc, bitmap, old };
    let len = (w * h) as usize;

    let px = |v: i32| (v as f32 * scale).round() as i32;
    let accent = if is_error { ACCENT_ERROR } else { ACCENT_OK };

    // Background + anti-aliased icon disc (blue for saved, orange for errors).
    let d = (ICON * scale).round();
    let r = d / 2.0;
    let (cx, cy) = ((18.0 * scale).round() + r, (h as f32 / 2.0).round());
    {
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, len);
        for y in 0..h {
            for x in 0..w {
                let dist = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                let cover = (r - dist + 0.5).clamp(0.0, 1.0);
                pixels[(y * w + x) as usize] = pack(mix(BACKGROUND, accent, cover), 255);
            }
        }
    }

    SetBkMode(hdc, TRANSPARENT.try_into().unwrap());
    let (ix, iy, d) = ((cx - r) as i32, (cy - r) as i32, d as i32);

    // Icon glyph (Segoe MDL2 Assets ships with Windows 10 and 11)
    let icon_font = font(px(16), false, "Segoe MDL2 Assets");
    let old_font = SelectObject(hdc, icon_font);
    SetTextColor(hdc, rgb(0xFF, 0xFF, 0xFF));
    let glyph = if is_error { "\u{E7BA}" } else { "\u{E73E}" }; // warning / check mark
    draw_text(hdc, glyph, RECT { left: ix, top: iy, right: ix + d, bottom: iy + d },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    // Title and subtitle
    let (text_left, text_right) = text_columns(w, scale);
    let title_font = font(px(15), true, "Segoe UI");
    SelectObject(hdc, title_font);
    draw_text(hdc, &title, RECT { left: text_left, top: px(15), right: text_right, bottom: px(37) },
        DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

    let subtitle_font = font(px(13), false, "Segoe UI");
    SelectObject(hdc, subtitle_font);
    SetTextColor(hdc, rgb(0xA9, 0xB0, 0xBD));
    draw_text(hdc, &subtitle,
        RECT { left: text_left, top: px(SUBTITLE_TOP), right: text_right, bottom: h - px(BOTTOM_PADDING) },
        SUBTITLE_FLAGS);

    SelectObject(hdc, old_font);
    DeleteObject(icon_font);
    DeleteObject(title_font);
    DeleteObject(subtitle_font);
    GdiFlush();

    let radius = RADIUS * scale;
    let stroke = scale.max(1.0).round();
    let (wf, hf) = (w as f32, h as f32);
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, len);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = (y * w + x) as usize;
            let outer = round_rect_coverage(fx, fy, 0.0, 0.0, wf, hf, radius);
            if outer <= 0.0 {
                pixels[i] = 0;
                continue;
            }
            let inner = round_rect_coverage(fx, fy, stroke, stroke, wf - stroke, hf - stroke, radius - stroke);
            let color = mix(unpack(pixels[i]), BORDER, 1.0 - inner);
            pixels[i] = premultiply(color, outer);
        }
    }

    Some(surface)
}

/// Horizontal bounds of the text column, in physical pixels.
fn text_columns(w: i32, scale: f32) -> (i32, i32) {
    let px = |v: i32| (v as f32 * scale).round() as i32;
    let icon_left = (18.0 * scale).round() as i32;
    let icon = (ICON * scale).round() as i32;
    (icon_left + icon + px(14), w - px(16))
}

/// Height the wrapped subtitle needs, capped at SUBTITLE_MAX_LINES lines.
unsafe fn measure_subtitle(subtitle: &str, w: i32, scale: f32) -> i32 {
    let px = |v: i32| (v as f32 * scale).round() as i32;
    let fallback = px(20);
    if subtitle.is_empty() {
        return fallback;
    }
    let hdc = CreateCompatibleDC(null_mut());
    if hdc.is_null() {
        return fallback;
    }
    let font = font(px(13), false, "Segoe UI");
    let old = SelectObject(hdc, font);

    let mut tm: TEXTMETRICW = zeroed();
    GetTextMetricsW(hdc, &mut tm);
    let line = tm.tmHeight.max(1);

    let (left, right) = text_columns(w, scale);
    let mut buf: Vec<u16> = subtitle.encode_utf16().collect();
    let mut rect = RECT { left, top: 0, right, bottom: 0 };
    DrawTextW(hdc, buf.as_mut_ptr(), buf.len() as i32, &mut rect, SUBTITLE_FLAGS | DT_CALCRECT);

    SelectObject(hdc, old);
    DeleteObject(font);
    DeleteDC(hdc);

    (rect.bottom - rect.top).clamp(line, line * SUBTITLE_MAX_LINES).max(fallback)
}

fn round_rect_coverage(x: f32, y: f32, left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> f32 {
    let radius = radius.max(0.0);
    let (cx, cy) = ((left + right) / 2.0, (top + bottom) / 2.0);
    let qx = (x - cx).abs() - ((right - left) / 2.0 - radius);
    let qy = (y - cy).abs() - ((bottom - top) / 2.0 - radius);
    let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
    (0.5 - dist).clamp(0.0, 1.0)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    (lerp(a.0, b.0), lerp(a.1, b.1), lerp(a.2, b.2))
}

fn pack((r, g, b): Rgb, a: u8) -> u32 {
    u32::from(b) | (u32::from(g) << 8) | (u32::from(r) << 16) | (u32::from(a) << 24)
}

fn unpack(p: u32) -> Rgb {
    ((p >> 16) as u8, (p >> 8) as u8, p as u8)
}

fn premultiply((r, g, b): Rgb, alpha: f32) -> u32 {
    let m = |c: u8| (c as f32 * alpha).round() as u8;
    pack((m(r), m(g), m(b)), (alpha * 255.0).round() as u8)
}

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
