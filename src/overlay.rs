use crate::config::{
    AccentColor, OverlayAnchor, OverlayAppearance, OverlayBgMode, OverlayBorderStyle,
    OverlayGeometry, OverlayIndicator, OverlayStyle, ThemeMode, UiLanguage,
};
use crate::d2d::{
    D2dEngine, WEIGHT_NORMAL, WEIGHT_SEMIBOLD, brush, draw_icon_check, draw_icon_close,
    draw_icon_copy, draw_icon_pause, draw_icon_play, draw_icon_settings, draw_text,
    fill_round_rect, pt_f, rect_f, rgba, stroke_round_rect,
};
use crate::i18n;
use crate::theme::{ThemePalette, accent_rgb};
use std::cell::RefCell;
use std::ptr;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{D2D1_ELLIPSE, ID2D1HwndRenderTarget};
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateRoundRectRgn,
    CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, EndPaint, FF_SWISS, FW_NORMAL,
    GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    MonitorFromWindow, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SetBkColor, SetTextColor, SetWindowRgn,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, SetFocus, VK_BACK, VK_CONTROL, VK_LCONTROL,
    VK_RCONTROL,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CallWindowProcW, CreateWindowExW, DefWindowProcW, ES_AUTOVSCROLL,
    ES_MULTILINE, GWL_EXSTYLE, GWLP_WNDPROC, GetClientRect, GetCursorPos, GetForegroundWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, HWND_TOPMOST, IDC_ARROW,
    IDC_HAND, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LWA_ALPHA,
    LoadCursorW, PostMessageW, RegisterClassExW, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SendMessageW, SetCursor, SetForegroundWindow,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowLongW, SetWindowPos, SetWindowTextW,
    ShowWindow, WM_CHAR, WM_CTLCOLOREDIT, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFONT, WM_USER, WNDCLASSEXW,
    WNDPROC, WS_CHILD, WS_CLIPCHILDREN, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_TABSTOP,
};

pub const WM_OVERLAY_CYCLE_LANG: u32 = WM_USER + 20;
pub const WM_OVERLAY_PAUSE_RESUME: u32 = WM_USER + 21;
pub const WM_OVERLAY_INSERT: u32 = WM_USER + 22;
pub const WM_OVERLAY_CANCEL: u32 = WM_USER + 23;
pub const WM_OVERLAY_GEOM_CHANGED: u32 = WM_USER + 24;
pub const WM_OVERLAY_OPEN_SETTINGS: u32 = WM_USER + 25;
pub const WM_OVERLAY_COPY: u32 = WM_USER + 26;

const MIN_WIDTH: f32 = 360.0;
const MAX_WIDTH: f32 = 1200.0;
const MIN_HEIGHT_COMPACT: f32 = 48.0;
const MIN_HEIGHT_CARD: f32 = 84.0;
const MAX_HEIGHT: f32 = 380.0;
const EDGE_HIT: f32 = 7.0;

const FOOTER_H: f32 = 32.0;
const BTN_SIZE: f32 = 24.0;
const BTN_GAP: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoverTarget {
    None,
    DragArea,
    LangBadge,
    TextArea,
    PauseResumeBtn,
    CopyBtn,
    InsertBtn,
    CancelBtn,
    SettingsBtn,
    ResizeLeft,
    ResizeRight,
    ResizeTop,
    ResizeBottom,
    ResizeTopLeft,
    ResizeTopRight,
    ResizeBottomLeft,
    ResizeBottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragMode {
    None,
    Move,
    Resize(HoverTarget),
}

struct OverlayGfx {
    d2d: D2dEngine,
    rt: Option<ID2D1HwndRenderTarget>,
    rt_w: u32,
    rt_h: u32,
    fmt_text: IDWriteTextFormat,
    fmt_text_single: IDWriteTextFormat,
    fmt_badge: IDWriteTextFormat,
    fmt_status: IDWriteTextFormat,
}

struct OverlayState {
    main_hwnd: isize,
    visible: bool,
    paused: bool,
    prefix: String,
    committed: String,
    partial: String,
    lang_badge: String,
    rms: f32,
    finalizing: bool,
    tick: u32,
    hover: HoverTarget,
    edit_hwnd: isize,
    edit_bg_brush: isize,
    edit_font: isize,
    ui_lang: UiLanguage,
    theme_mode: ThemeMode,
    accent: AccentColor,
    palette: ThemePalette,
    look: OverlayAppearance,
    bg_rgb_eff: (u8, u8, u8),
    text_rgb_eff: (u8, u8, u8),
    show_copy_btn: bool,
    orig_edit_proc: WNDPROC,
    geom: OverlayGeometry,
    target_hwnd: isize,
    drag_mode: DragMode,
    drag_start_cursor: POINT,
    drag_start_rect: RECT,
    did_drag_move: bool,
    rgn_w: i32,
    rgn_h: i32,
    gfx: Option<OverlayGfx>,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self {
            main_hwnd: 0,
            visible: false,
            paused: false,
            prefix: String::new(),
            committed: String::new(),
            partial: String::new(),
            lang_badge: "AUTO".to_string(),
            rms: 0.0,
            finalizing: false,
            tick: 0,
            hover: HoverTarget::None,
            edit_hwnd: 0,
            edit_bg_brush: 0,
            edit_font: 0,
            ui_lang: UiLanguage::Ru,
            theme_mode: ThemeMode::System,
            accent: AccentColor::Purple,
            palette: ThemePalette::resolve(ThemeMode::Dark, AccentColor::Purple),
            look: OverlayAppearance::default(),
            bg_rgb_eff: (17, 17, 21),
            text_rgb_eff: (245, 246, 250),
            show_copy_btn: true,
            orig_edit_proc: None,
            geom: OverlayGeometry::default(),
            target_hwnd: 0,
            drag_mode: DragMode::None,
            drag_start_cursor: POINT { x: 0, y: 0 },
            drag_start_rect: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            did_drag_move: false,
            rgn_w: 0,
            rgn_h: 0,
            gfx: None,
        }
    }
}

thread_local! {
    static STATE: RefCell<OverlayState> = RefCell::new(OverlayState::default());
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn dpi_scale(hwnd: HWND) -> f32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
    }
}

pub struct OverlayWindow {
    pub hwnd: HWND,
    width_dip: i32,
    height_dip: i32,
}

struct LayoutRects {
    dot_cx: f32,
    dot_cy: f32,
    status_rc: Option<D2D_RECT_F>,
    divider_y: Option<f32>,
    lang_rc: D2D_RECT_F,
    text_rc: D2D_RECT_F,
    pause_rc: D2D_RECT_F,
    copy_rc: Option<D2D_RECT_F>,
    insert_rc: D2D_RECT_F,
    cancel_rc: D2D_RECT_F,
    settings_rc: D2D_RECT_F,
}

fn compute_layout(w: f32, h: f32, badge_len: usize, style: OverlayStyle, show_copy: bool) -> LayoutRects {
    let badge_w = if badge_len > 2 { 42.0 } else { 30.0 };
    let badge_h = 20.0;

    let make_right_btns = |cy: f32| {
        let btn_y = cy - BTN_SIZE * 0.5;
        let settings_x = w - 12.0 - BTN_SIZE;
        let cancel_x = settings_x - BTN_GAP - BTN_SIZE;
        let insert_x = cancel_x - BTN_GAP - BTN_SIZE;
        let (copy_rc, pause_x) = if show_copy {
            let cx = insert_x - BTN_GAP - BTN_SIZE;
            (
                Some(rect_f(cx, btn_y, cx + BTN_SIZE, btn_y + BTN_SIZE)),
                cx - BTN_GAP - BTN_SIZE,
            )
        } else {
            (None, insert_x - BTN_GAP - BTN_SIZE)
        };
        (
            rect_f(pause_x, btn_y, pause_x + BTN_SIZE, btn_y + BTN_SIZE),
            copy_rc,
            rect_f(insert_x, btn_y, insert_x + BTN_SIZE, btn_y + BTN_SIZE),
            rect_f(cancel_x, btn_y, cancel_x + BTN_SIZE, btn_y + BTN_SIZE),
            rect_f(settings_x, btn_y, settings_x + BTN_SIZE, btn_y + BTN_SIZE),
        )
    };

    match style {
        OverlayStyle::Card => {
            let footer_top = h - FOOTER_H;
            let footer_cy = footer_top + FOOTER_H * 0.5;
            let (pause_rc, copy_rc, insert_rc, cancel_rc, settings_rc) = make_right_btns(footer_cy);

            let lang_x = (pause_rc.left - 8.0 - badge_w).max(118.0);
            let status_rc = rect_f(28.0, footer_top, (lang_x - 8.0).max(80.0), h);
            let lang_rc = rect_f(
                lang_x,
                footer_cy - badge_h * 0.5,
                lang_x + badge_w,
                footer_cy + badge_h * 0.5,
            );
            let text_rc = rect_f(16.0, 12.0, (w - 16.0).max(80.0), (footer_top - 6.0).max(34.0));

            LayoutRects {
                dot_cx: 17.0,
                dot_cy: footer_cy,
                status_rc: Some(status_rc),
                divider_y: Some(footer_top),
                lang_rc,
                text_rc,
                pause_rc,
                copy_rc,
                insert_rc,
                cancel_rc,
                settings_rc,
            }
        }
        OverlayStyle::Compact => {
            let cy = h * 0.5;
            let (pause_rc, copy_rc, insert_rc, cancel_rc, settings_rc) = make_right_btns(cy);
            let lang_x = (pause_rc.left - 8.0 - badge_w).max(80.0);
            let lang_rc = rect_f(
                lang_x,
                cy - badge_h * 0.5,
                lang_x + badge_w,
                cy + badge_h * 0.5,
            );
            let text_left = 30.0;
            let text_right = (lang_x - 10.0).max(text_left + 40.0);

            LayoutRects {
                dot_cx: 17.0,
                dot_cy: cy,
                status_rc: None,
                divider_y: None,
                lang_rc,
                text_rc: rect_f(text_left, 8.0, text_right, h - 8.0),
                pause_rc,
                copy_rc,
                insert_rc,
                cancel_rc,
                settings_rc,
            }
        }
    }
}

fn pt_in_rect_f(rc: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn hit_test(
    w: f32,
    h: f32,
    badge_len: usize,
    style: OverlayStyle,
    show_copy: bool,
    x: f32,
    y: f32,
) -> HoverTarget {
    let on_l = x < EDGE_HIT;
    let on_r = x >= w - EDGE_HIT;
    let on_t = y < EDGE_HIT;
    let on_b = y >= h - EDGE_HIT;

    if on_t && on_l {
        return HoverTarget::ResizeTopLeft;
    }
    if on_t && on_r {
        return HoverTarget::ResizeTopRight;
    }
    if on_b && on_l {
        return HoverTarget::ResizeBottomLeft;
    }
    if on_b && on_r {
        return HoverTarget::ResizeBottomRight;
    }
    if on_l {
        return HoverTarget::ResizeLeft;
    }
    if on_r {
        return HoverTarget::ResizeRight;
    }
    if on_t {
        return HoverTarget::ResizeTop;
    }
    if on_b {
        return HoverTarget::ResizeBottom;
    }

    let l = compute_layout(w, h, badge_len, style, show_copy);
    if pt_in_rect_f(&l.lang_rc, x, y) {
        HoverTarget::LangBadge
    } else if pt_in_rect_f(&l.pause_rc, x, y) {
        HoverTarget::PauseResumeBtn
    } else if l.copy_rc.as_ref().is_some_and(|rc| pt_in_rect_f(rc, x, y)) {
        HoverTarget::CopyBtn
    } else if pt_in_rect_f(&l.insert_rc, x, y) {
        HoverTarget::InsertBtn
    } else if pt_in_rect_f(&l.cancel_rc, x, y) {
        HoverTarget::CancelBtn
    } else if pt_in_rect_f(&l.settings_rc, x, y) {
        HoverTarget::SettingsBtn
    } else if pt_in_rect_f(&l.text_rc, x, y) {
        HoverTarget::TextArea
    } else {
        HoverTarget::DragArea
    }
}

fn active_monitor_work_area(target_hwnd: isize) -> RECT {
    unsafe {
        let mut hmon = if target_hwnd != 0 {
            MonitorFromWindow(target_hwnd as HWND, MONITOR_DEFAULTTONEAREST)
        } else {
            ptr::null_mut()
        };

        if hmon.is_null() {
            let fg = GetForegroundWindow();
            if !fg.is_null() {
                hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            }
        }

        if hmon.is_null() {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        }

        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
            return mi.rcWork;
        }
    }
    RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    }
}

fn compute_window_pos_px(work: RECT, w_px: i32, h_px: i32, scale: f32, geom: OverlayGeometry) -> (i32, i32) {
    let margin = (geom.bottom_margin as f32 * scale).round() as i32;
    let off_x = (geom.offset_x as f32 * scale).round() as i32;
    let pad = (24.0 * scale).round() as i32;

    let (base_x, base_y) = match geom.anchor {
        OverlayAnchor::BottomCenter => (
            work.left + ((work.right - work.left) - w_px) / 2,
            work.bottom - h_px - margin,
        ),
        OverlayAnchor::TopCenter => (
            work.left + ((work.right - work.left) - w_px) / 2,
            work.top + margin.min((120.0 * scale) as i32),
        ),
        OverlayAnchor::BottomRight => (work.right - w_px - pad, work.bottom - h_px - margin),
        OverlayAnchor::BottomLeft => (work.left + pad, work.bottom - h_px - margin),
        OverlayAnchor::Center => (
            work.left + ((work.right - work.left) - w_px) / 2,
            work.top + ((work.bottom - work.top) - h_px) / 2,
        ),
    };

    let min_x = work.left + 8;
    let max_x = (work.right - w_px - 8).max(min_x);
    let x = (base_x + off_x).clamp(min_x, max_x);

    let min_y = work.top + 8;
    let max_y = (work.bottom - h_px - 8).max(min_y);
    let y = base_y.clamp(min_y, max_y);
    (x, y)
}

fn layout_edit_child(hwnd: HWND, w_px: i32, h_px: i32, edit_hwnd: isize, badge_len: usize, style: OverlayStyle, show_copy: bool) {
    if edit_hwnd == 0 {
        return;
    }
    let scale = dpi_scale(hwnd);
    let w_dip = w_px as f32 / scale;
    let h_dip = h_px as f32 / scale;
    let l = compute_layout(w_dip, h_dip, badge_len, style, show_copy);

    let edit_x = (l.text_rc.left * scale).round() as i32;
    let edit_w = ((l.text_rc.right - l.text_rc.left) * scale).round().max(80.0) as i32;
    let avail_h = (l.text_rc.bottom - l.text_rc.top).max(20.0);
    // Exact same (left, top) as DirectWrite text so switching to edit causes ZERO text shift!
    let (edit_y_dip, edit_h_dip) = if style == OverlayStyle::Compact && h_dip <= 60.0 {
        ((h_dip - 20.0) * 0.5, 22.0)
    } else {
        (l.text_rc.top, avail_h.max(22.0))
    };

    unsafe {
        SetWindowPos(
            edit_hwnd as HWND,
            ptr::null_mut(),
            edit_x,
            (edit_y_dip * scale).round() as i32,
            edit_w,
            (edit_h_dip * scale).round() as i32,
            SWP_NOACTIVATE,
        );
    }
}

fn resolve_overlay_bg_text(pal: &ThemePalette, accent: AccentColor, look: &OverlayAppearance) -> ((u8, u8, u8), (u8, u8, u8)) {
    let bg_rgb = match look.bg {
        OverlayBgMode::Theme => pal.bg_rgb,
        OverlayBgMode::AccentTint => {
            let (ar, ag, ab) = accent_rgb(accent);
            if pal.is_dark {
                (
                    (14.0 + ar as f32 * 0.16).min(255.0) as u8,
                    (12.0 + ag as f32 * 0.16).min(255.0) as u8,
                    (20.0 + ab as f32 * 0.20).min(255.0) as u8,
                )
            } else {
                (
                    (244.0 - (255.0 - ar as f32) * 0.10).clamp(210.0, 255.0) as u8,
                    (244.0 - (255.0 - ag as f32) * 0.10).clamp(210.0, 255.0) as u8,
                    (248.0 - (255.0 - ab as f32) * 0.10).clamp(210.0, 255.0) as u8,
                )
            }
        }
        OverlayBgMode::Custom { r, g, b } => (r, g, b),
    };
    let lum = 0.299 * (bg_rgb.0 as f32) + 0.587 * (bg_rgb.1 as f32) + 0.114 * (bg_rgb.2 as f32);
    let text_rgb = if lum > 145.0 { (20, 20, 28) } else { (245, 246, 250) };
    (bg_rgb, text_rgb)
}

fn ensure_round_rgn(hwnd: HWND, w_px: i32, h_px: i32) {
    let (need, corner_dip) = STATE.with(|s| {
        let mut st = s.borrow_mut();
        let rad = st.look.corners.radius_dip();
        if st.rgn_w != w_px || st.rgn_h != h_px {
            st.rgn_w = w_px;
            st.rgn_h = h_px;
            (true, rad)
        } else {
            (false, rad)
        }
    });
    if need {
        let scale = dpi_scale(hwnd);
        let r = (corner_dip * 2.0 * scale).round() as i32;
        unsafe {
            let rgn = CreateRoundRectRgn(0, 0, w_px + 1, h_px + 1, r, r);
            SetWindowRgn(hwnd, rgn, 1);
        }
    }
}

fn min_height_for(style: OverlayStyle) -> f32 {
    match style {
        OverlayStyle::Card => MIN_HEIGHT_CARD,
        OverlayStyle::Compact => MIN_HEIGHT_COMPACT,
    }
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CHAR && (wparam == 0x7F || wparam == 0x01 || wparam == 0x0A) {
        // Swallow the 0x7F control character produced by Ctrl+Backspace
        return 0;
    }
    if msg == WM_KEYDOWN {
        let ctrl = unsafe {
            ((GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_LCONTROL as i32) as u16 & 0x8000) != 0)
                || ((GetAsyncKeyState(VK_RCONTROL as i32) as u16 & 0x8000) != 0)
        };
        if ctrl {
            let vk = wparam as u16;
            if vk == 0x41 /* 'A' */ {
                unsafe {
                    SendMessageW(hwnd, 0x00B1 /* EM_SETSEL */, 0, -1isize);
                }
                return 0;
            }
            if vk == 0x0D /* VK_RETURN */ {
                let main_hwnd = STATE.with(|s| s.borrow().main_hwnd);
                if main_hwnd != 0 {
                    unsafe {
                        PostMessageW(main_hwnd as HWND, WM_OVERLAY_INSERT, 0, 0);
                    }
                }
                return 0;
            }
            if vk == VK_BACK || vk == 0x2E /* VK_DELETE */ {
                unsafe {
                    let mut sel_start: u32 = 0;
                    let mut sel_end: u32 = 0;
                    SendMessageW(
                        hwnd,
                        0x00B0, // EM_GETSEL
                        &mut sel_start as *mut u32 as WPARAM,
                        &mut sel_end as *mut u32 as LPARAM,
                    );
                    let len = GetWindowTextLengthW(hwnd);
                    if len > 0 {
                        let mut buf = vec![0u16; (len + 1) as usize];
                        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
                        let chars = &buf[..copied];
                        let is_sep = |c: u16| c == b' ' as u16 || c == b'\r' as u16 || c == b'\n' as u16;
                        if sel_start != sel_end {
                            let empty = [0u16];
                            SendMessageW(hwnd, 0x00C2 /* EM_REPLACESEL */, 1, empty.as_ptr() as LPARAM);
                        } else if vk == VK_BACK && sel_start > 0 {
                            let mut pos = (sel_start as usize).min(chars.len());
                            while pos > 0 && is_sep(chars[pos - 1]) {
                                pos -= 1;
                            }
                            while pos > 0 && !is_sep(chars[pos - 1]) {
                                pos -= 1;
                            }
                            SendMessageW(hwnd, 0x00B1 /* EM_SETSEL */, pos, sel_start as isize);
                            let empty = [0u16];
                            SendMessageW(hwnd, 0x00C2 /* EM_REPLACESEL */, 1, empty.as_ptr() as LPARAM);
                        } else if vk == 0x2E && (sel_start as usize) < chars.len() {
                            let mut pos = sel_start as usize;
                            while pos < chars.len() && !is_sep(chars[pos]) {
                                pos += 1;
                            }
                            while pos < chars.len() && is_sep(chars[pos]) {
                                pos += 1;
                            }
                            SendMessageW(hwnd, 0x00B1 /* EM_SETSEL */, sel_start as usize, pos as isize);
                            let empty = [0u16];
                            SendMessageW(hwnd, 0x00C2 /* EM_REPLACESEL */, 1, empty.as_ptr() as LPARAM);
                        }
                    }
                }
                return 0;
            }
        }
    }

    let orig = STATE.with(|s| s.borrow().orig_edit_proc);
    unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) }
}

impl OverlayWindow {
    pub fn create(
        main_hwnd: HWND,
        geom: OverlayGeometry,
        ui_lang: UiLanguage,
        theme_mode: ThemeMode,
        accent: AccentColor,
        look: OverlayAppearance,
        show_copy_btn: bool,
    ) -> Result<Self, String> {
        let d2d = D2dEngine::new()?;
        let fs = (look.font_size as f32).clamp(12.0, 22.0);
        // Use WEIGHT_NORMAL (400) in BOTH DirectWrite and Win32 GDI EDIT so fonts match 100% identically!
        let fmt_text = d2d.text_format(fs, WEIGHT_NORMAL, false, false, true)?;
        let fmt_text_single = d2d.text_format(fs, WEIGHT_NORMAL, false, true, false)?;
        let fmt_badge = d2d.text_format(10.5, WEIGHT_SEMIBOLD, true, true, false)?;
        let fmt_status = d2d.text_format(11.0, WEIGHT_SEMIBOLD, false, true, false)?;

        unsafe {
            let hinstance = GetModuleHandleW(ptr::null());
            let class_name = to_wide("ZorOverlayClass");
            let arrow = LoadCursorW(ptr::null_mut(), IDC_ARROW);

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(overlay_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: arrow,
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            RegisterClassExW(&wc);

            let ex_style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
            let min_h = min_height_for(geom.style) as i32;
            let init_w = geom.width.unwrap_or(440).clamp(MIN_WIDTH as i32, MAX_WIDTH as i32);
            let init_h = geom.height.unwrap_or(min_h).clamp(min_h, MAX_HEIGHT as i32);

            let hwnd = CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                to_wide("ZOR Overlay").as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                init_w,
                init_h,
                ptr::null_mut(),
                ptr::null_mut(),
                hinstance,
                ptr::null(),
            );

            if hwnd.is_null() {
                return Err("Не удалось создать окно оверлея".to_string());
            }

            let alpha = ((look.opacity.clamp(50, 100) as u16) * 255 / 100) as u8;
            SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);

            let corner_pref = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner_pref as *const _ as *const _,
                std::mem::size_of_val(&corner_pref) as u32,
            );

            let edit_hwnd = CreateWindowExW(
                0,
                to_wide("EDIT").as_ptr(),
                to_wide("").as_ptr(),
                WS_CHILD | WS_TABSTOP | (ES_MULTILINE as u32) | (ES_AUTOVSCROLL as u32),
                16,
                12,
                200,
                24,
                hwnd,
                ptr::null_mut(),
                hinstance,
                ptr::null(),
            );

            let scale = dpi_scale(hwnd);
            let font_name = to_wide("Segoe UI");
            let edit_font = CreateFontW(
                -(fs * scale).round() as i32,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32,
                font_name.as_ptr(),
            );
            let pal = ThemePalette::resolve(theme_mode, accent);
            let (bg_rgb_eff, text_rgb_eff) = resolve_overlay_bg_text(&pal, accent, &look);
            let edit_bg_brush = CreateSolidBrush(rgb(bg_rgb_eff.0, bg_rgb_eff.1, bg_rgb_eff.2));

            let mut orig_edit_proc: WNDPROC = None;
            if !edit_hwnd.is_null() {
                SendMessageW(edit_hwnd, WM_SETFONT, edit_font as WPARAM, 1);
                SendMessageW(edit_hwnd, 0x00D3 /* EM_SETMARGINS */, 3 /* EC_LEFTMARGIN | EC_RIGHTMARGIN */, 0);
                let prev = SetWindowLongPtrW(edit_hwnd, GWLP_WNDPROC, edit_subclass_proc as *const () as isize);
                if prev != 0 {
                    orig_edit_proc = Some(std::mem::transmute(prev));
                }
            }

            STATE.with(|s| {
                let mut st = s.borrow_mut();
                st.main_hwnd = main_hwnd as isize;
                st.edit_hwnd = edit_hwnd as isize;
                st.edit_bg_brush = edit_bg_brush as isize;
                st.edit_font = edit_font as isize;
                st.ui_lang = ui_lang;
                st.theme_mode = theme_mode;
                st.accent = accent;
                st.palette = pal;
                st.look = look;
                st.bg_rgb_eff = bg_rgb_eff;
                st.text_rgb_eff = text_rgb_eff;
                st.show_copy_btn = show_copy_btn;
                st.orig_edit_proc = orig_edit_proc;
                st.geom = geom;
                st.gfx = Some(OverlayGfx {
                    d2d,
                    rt: None,
                    rt_w: 0,
                    rt_h: 0,
                    fmt_text,
                    fmt_text_single,
                    fmt_badge,
                    fmt_status,
                });
            });

            let mut win = Self {
                hwnd,
                width_dip: init_w,
                height_dip: init_h,
            };
            win.reposition(init_w, init_h, false);
            Ok(win)
        }
    }

    pub fn set_appearance(
        &mut self,
        lang: UiLanguage,
        theme_mode: ThemeMode,
        accent: AccentColor,
        look: OverlayAppearance,
        show_copy_btn: bool,
    ) {
        let pal = ThemePalette::resolve(theme_mode, accent);
        let (bg_rgb_eff, text_rgb_eff) = resolve_overlay_bg_text(&pal, accent, &look);
        let new_brush = unsafe { CreateSolidBrush(rgb(bg_rgb_eff.0, bg_rgb_eff.1, bg_rgb_eff.2)) };
        let alpha = ((look.opacity.clamp(50, 100) as u16) * 255 / 100) as u8;
        let scale = dpi_scale(self.hwnd);
        let fs = (look.font_size as f32).clamp(12.0, 22.0);
        let mut corners_changed = false;
        let mut pending_font_update: Option<(isize, isize, isize)> = None;

        STATE.with(|s| {
            let mut st = s.borrow_mut();
            let font_changed = st.look.font_size != look.font_size;
            corners_changed = st.look.corners != look.corners;
            st.ui_lang = lang;
            st.theme_mode = theme_mode;
            st.accent = accent;
            st.palette = pal;
            st.look = look;
            st.bg_rgb_eff = bg_rgb_eff;
            st.text_rgb_eff = text_rgb_eff;
            st.show_copy_btn = show_copy_btn;

            let old = st.edit_bg_brush;
            st.edit_bg_brush = new_brush as isize;
            if old != 0 {
                unsafe {
                    windows_sys::Win32::Graphics::Gdi::DeleteObject(old as _);
                }
            }

            if font_changed {
                if let Some(gfx) = st.gfx.as_mut() {
                    if let Ok(ft) = gfx.d2d.text_format(fs, WEIGHT_NORMAL, false, false, true) {
                        gfx.fmt_text = ft;
                    }
                    if let Ok(fts) = gfx.d2d.text_format(fs, WEIGHT_NORMAL, false, true, false) {
                        gfx.fmt_text_single = fts;
                    }
                }
                let font_name = to_wide("Segoe UI");
                let new_font = unsafe {
                    CreateFontW(
                        -(fs * scale).round() as i32,
                        0,
                        0,
                        0,
                        FW_NORMAL as i32,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET as u32,
                        OUT_DEFAULT_PRECIS as u32,
                        CLIP_DEFAULT_PRECIS as u32,
                        CLEARTYPE_QUALITY as u32,
                        (DEFAULT_PITCH | FF_SWISS) as u32,
                        font_name.as_ptr(),
                    )
                };
                let old_f = st.edit_font;
                st.edit_font = new_font as isize;
                pending_font_update = Some((st.edit_hwnd, new_font as isize, old_f));
            }
            if corners_changed {
                st.rgn_w = 0;
                st.rgn_h = 0;
            }
        });
        unsafe {
            if let Some((edit_hwnd, new_font, old_f)) = pending_font_update {
                if edit_hwnd != 0 {
                    SendMessageW(edit_hwnd as HWND, WM_SETFONT, new_font as WPARAM, 1);
                }
                if old_f != 0 {
                    windows_sys::Win32::Graphics::Gdi::DeleteObject(old_f as _);
                }
            }
            SetLayeredWindowAttributes(self.hwnd, 0, alpha, LWA_ALPHA);
            if corners_changed {
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(self.hwnd, &mut rc);
                ensure_round_rgn(self.hwnd, rc.right - rc.left, rc.bottom - rc.top);
            }
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    pub fn geometry(&self) -> OverlayGeometry {
        STATE.with(|s| s.borrow().geom)
    }

    pub fn apply_geometry(&mut self, geom: OverlayGeometry) {
        STATE.with(|s| {
            s.borrow_mut().geom = geom;
        });
        let full_text = self.current_text();
        let is_paused = self.is_paused();
        let (w, h) = self.desired_size(&full_text, is_paused);
        let is_vis = STATE.with(|s| s.borrow().visible);
        self.reposition(w, h, is_vis);
        unsafe {
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    pub fn reset_geometry(&mut self) {
        self.apply_geometry(OverlayGeometry::default());
    }

    pub fn show_recording(&mut self, target_hwnd: isize, lang_badge: &str, prefix: String) {
        self.set_no_activate(true);
        self.hide_edit_box();

        STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.target_hwnd = target_hwnd;
            st.visible = true;
            st.paused = false;
            st.prefix = prefix;
            st.committed.clear();
            st.partial.clear();
            st.lang_badge = lang_badge.to_string();
            st.rms = 0.0;
            st.finalizing = false;
            st.tick = 0;
            st.hover = HoverTarget::None;
            st.drag_mode = DragMode::None;
        });
        self.resize_and_paint(true);
    }

    pub fn show_paused(&mut self, full_text: &str, lang_badge: &str, focus_edit: bool) {
        self.set_no_activate(false);

        let (was_visible, style) = STATE.with(|s| {
            let mut st = s.borrow_mut();
            let v = st.visible;
            st.visible = true;
            st.paused = true;
            st.prefix = full_text.to_string();
            st.committed.clear();
            st.partial.clear();
            st.lang_badge = lang_badge.to_string();
            st.rms = 0.0;
            st.finalizing = false;
            (v, st.geom.style)
        });

        let (needed_w, needed_h) = measure_pill_size(full_text, true, style);
        let target_w = if was_visible {
            self.width_dip.max(needed_w)
        } else {
            self.desired_size(full_text, true).0
        };
        let target_h = if was_visible {
            self.height_dip.max(needed_h)
        } else {
            self.desired_size(full_text, true).1
        };

        if !was_visible || target_w != self.width_dip || target_h != self.height_dip {
            self.reposition(target_w, target_h, true);
        }
        self.show_edit_box(full_text, focus_edit);
        unsafe {
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    pub fn read_edit_text(&self) -> String {
        let edit_hwnd = STATE.with(|s| s.borrow().edit_hwnd);
        if edit_hwnd == 0 {
            return self.current_text();
        }
        unsafe {
            let len = GetWindowTextLengthW(edit_hwnd as HWND);
            if len <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(edit_hwnd as HWND, buf.as_mut_ptr(), buf.len() as i32);
            String::from_utf16_lossy(&buf[..copied.max(0) as usize])
        }
    }

    pub fn current_text(&self) -> String {
        STATE.with(|s| {
            let st = s.borrow();
            combine_all(&st.prefix, &st.committed, &st.partial)
        })
    }

    pub fn is_paused(&self) -> bool {
        STATE.with(|s| s.borrow().paused)
    }

    pub fn update_lang_badge(&mut self, badge: &str) {
        STATE.with(|s| {
            s.borrow_mut().lang_badge = badge.to_string();
        });
        unsafe {
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    pub fn update_live(&mut self, committed: String, partial: String, lang_badge: String, rms: f32) {
        let (skip_resize, is_dragging) = STATE.with(|s| {
            let mut st = s.borrow_mut();
            if st.paused {
                return (true, true);
            }
            let text_changed = st.committed != committed || st.partial != partial;
            st.committed = committed;
            st.partial = partial;
            st.lang_badge = lang_badge;
            st.rms = st.rms * 0.45 + rms * 0.55;
            (!text_changed, st.drag_mode != DragMode::None)
        });

        // Never resize or disturb window position while user is dragging/resizing!
        if is_dragging {
            return;
        }
        if skip_resize {
            unsafe {
                InvalidateRect(self.hwnd, ptr::null(), 0);
            }
        } else {
            self.resize_and_paint(false);
        }
    }

    pub fn set_finalizing(&mut self) {
        STATE.with(|s| {
            s.borrow_mut().finalizing = true;
        });
        unsafe {
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    pub fn pulse_tick(&mut self) {
        let should_paint = STATE.with(|s| {
            let mut st = s.borrow_mut();
            if st.visible && !st.paused && st.drag_mode == DragMode::None {
                st.tick = st.tick.wrapping_add(1);
                true
            } else {
                false
            }
        });
        if should_paint {
            unsafe {
                InvalidateRect(self.hwnd, ptr::null(), 0);
            }
        }
    }

    pub fn shutdown(&mut self) {
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.gfx = None;
            st.visible = false;
            if st.edit_bg_brush != 0 {
                unsafe {
                    windows_sys::Win32::Graphics::Gdi::DeleteObject(st.edit_bg_brush as _);
                }
                st.edit_bg_brush = 0;
            }
            if st.edit_font != 0 {
                unsafe {
                    windows_sys::Win32::Graphics::Gdi::DeleteObject(st.edit_font as _);
                }
                st.edit_font = 0;
            }
        });
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.hwnd);
        }
    }

    pub fn hide(&mut self) {
        self.hide_edit_box();
        self.set_no_activate(true);
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.visible = false;
            st.paused = false;
            st.finalizing = false;
            st.hover = HoverTarget::None;
            st.drag_mode = DragMode::None;
        });
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    fn set_no_activate(&self, no_activate: bool) {
        unsafe {
            let cur = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let next = if no_activate {
                cur | WS_EX_NOACTIVATE
            } else {
                cur & !WS_EX_NOACTIVATE
            };
            if next != cur {
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, next as i32);
            }
        }
    }

    fn show_edit_box(&self, text: &str, focus: bool) {
        let (edit_hwnd, badge_len, style, show_copy) = STATE.with(|s| {
            let st = s.borrow();
            (st.edit_hwnd, st.lang_badge.len(), st.geom.style, st.show_copy_btn)
        });
        if edit_hwnd == 0 {
            return;
        }
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            GetClientRect(self.hwnd, &mut rc);
        }
        let normalized = text.replace("\r\n", "\n").replace('\n', "\r\n");
        layout_edit_child(
            self.hwnd,
            rc.right - rc.left,
            rc.bottom - rc.top,
            edit_hwnd,
            badge_len,
            style,
            show_copy,
        );
        unsafe {
            SetWindowTextW(edit_hwnd as HWND, to_wide(&normalized).as_ptr());
            ShowWindow(edit_hwnd as HWND, SW_SHOW);
            if focus {
                SetForegroundWindow(self.hwnd);
                SetFocus(edit_hwnd as HWND);
                let len = normalized.encode_utf16().count();
                SendMessageW(edit_hwnd as HWND, 0x00B1 /* EM_SETSEL */, len, len as isize);
            }
        }
    }

    fn hide_edit_box(&self) {
        let edit_hwnd = STATE.with(|s| s.borrow().edit_hwnd);
        if edit_hwnd != 0 {
            unsafe {
                ShowWindow(edit_hwnd as HWND, SW_HIDE);
            }
        }
    }

    fn desired_size(&self, text: &str, is_paused: bool) -> (i32, i32) {
        let geom = STATE.with(|s| s.borrow().geom);
        let (auto_w, auto_h) = measure_pill_size(text, is_paused, geom.style);
        let min_h = min_height_for(geom.style) as i32;
        let w = geom
            .width
            .map(|cw| cw.clamp(MIN_WIDTH as i32, MAX_WIDTH as i32))
            .unwrap_or(auto_w);
        let h = geom
            .height
            .map(|ch| ch.clamp(min_h, MAX_HEIGHT as i32))
            .unwrap_or(auto_h);
        (w, h)
    }

    fn resize_and_paint(&mut self, force_show: bool) {
        let full_text = self.current_text();
        let is_paused = self.is_paused();
        let (w, h) = self.desired_size(&full_text, is_paused);
        if force_show || w != self.width_dip || h != self.height_dip {
            self.reposition(w, h, true);
        }
        unsafe {
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    fn reposition(&mut self, w_dip: i32, h_dip: i32, show: bool) {
        self.width_dip = w_dip;
        self.height_dip = h_dip;
        let (target_hwnd, geom, paused, edit_hwnd, badge_len, show_copy) = STATE.with(|s| {
            let st = s.borrow();
            (
                st.target_hwnd,
                st.geom,
                st.paused,
                st.edit_hwnd,
                st.lang_badge.len(),
                st.show_copy_btn,
            )
        });
        let scale = dpi_scale(self.hwnd);
        let w_px = (w_dip as f32 * scale).round() as i32;
        let h_px = (h_dip as f32 * scale).round() as i32;

        let work = active_monitor_work_area(target_hwnd);
        let (x, y) = compute_window_pos_px(work, w_px, h_px, scale, geom);

        ensure_round_rgn(self.hwnd, w_px, h_px);

        unsafe {
            let flags = if show {
                SWP_NOACTIVATE | SWP_SHOWWINDOW
            } else {
                SWP_NOACTIVATE
            };
            SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w_px, h_px, flags);
            if show {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
        if paused {
            layout_edit_child(self.hwnd, w_px, h_px, edit_hwnd, badge_len, geom.style, show_copy);
        }
    }
}

fn combine_all(prefix: &str, committed: &str, partial: &str) -> String {
    let mut out = String::new();
    for raw in [prefix, committed, partial] {
        let p = raw.trim_matches(|c| c == ' ' || c == '\t');
        if p.is_empty() {
            continue;
        }
        if !out.is_empty() && !out.ends_with('\n') && !p.starts_with('\n') {
            out.push(' ');
        }
        out.push_str(p);
    }
    out
}

fn measure_pill_size(text: &str, is_paused: bool, style: OverlayStyle) -> (i32, i32) {
    let total_chars = text.chars().count() as i32;
    let lines: Vec<&str> = text.split('\n').collect();
    let max_line_chars = lines
        .iter()
        .map(|l| l.chars().count() as i32)
        .max()
        .unwrap_or(0);

    match style {
        OverlayStyle::Card => {
            if total_chars == 0 {
                return (440, MIN_HEIGHT_CARD as i32);
            }
            let char_w = 9;
            let raw_w = 36 + (max_line_chars * char_w);
            let quantized_w = ((raw_w + 47) / 48) * 48;
            let w = quantized_w.clamp(440, 680);
            let text_area_w = (w - 32).max(200);
            let est_lines: i32 = lines
                .iter()
                .map(|l| {
                    let lc = l.chars().count() as i32;
                    if lc == 0 {
                        1
                    } else {
                        ((lc * char_w) + text_area_w - 1) / text_area_w
                    }
                })
                .sum();
            let line_h = 22;
            let text_h = if is_paused {
                (est_lines.clamp(1, 7) * line_h).max(28)
            } else {
                (est_lines.clamp(1, 5) * line_h).max(26)
            };
            let h = (text_h + FOOTER_H as i32 + 24).clamp(MIN_HEIGHT_CARD as i32, 240);
            (w, h)
        }
        OverlayStyle::Compact => {
            if total_chars == 0 {
                return (MIN_WIDTH as i32, MIN_HEIGHT_COMPACT as i32);
            }
            let chrome = 216;
            let char_w = 9;
            let raw_w = chrome + (max_line_chars * char_w);
            let w = raw_w.clamp(MIN_WIDTH as i32, 740);
            let text_area_w = (w - chrome).max(160);
            let est_lines: i32 = lines
                .iter()
                .map(|l| {
                    let lc = l.chars().count() as i32;
                    if lc == 0 {
                        1
                    } else {
                        ((lc * char_w) + text_area_w - 1) / text_area_w
                    }
                })
                .sum();
            let line_h = 21;
            let h = if est_lines <= 1 {
                MIN_HEIGHT_COMPACT as i32
            } else if is_paused {
                (est_lines.clamp(2, 7) * line_h + 24).clamp(70, 196)
            } else {
                (est_lines.clamp(2, 5) * line_h + 20).clamp(66, 140)
            };
            (w, h)
        }
    }
}

fn cursor_for_hover(hover: HoverTarget) -> *const u16 {
    match hover {
        HoverTarget::LangBadge
        | HoverTarget::PauseResumeBtn
        | HoverTarget::CopyBtn
        | HoverTarget::InsertBtn
        | HoverTarget::CancelBtn
        | HoverTarget::SettingsBtn
        | HoverTarget::TextArea => IDC_HAND,
        HoverTarget::DragArea => IDC_SIZEALL,
        HoverTarget::ResizeLeft | HoverTarget::ResizeRight => IDC_SIZEWE,
        HoverTarget::ResizeTop | HoverTarget::ResizeBottom => IDC_SIZENS,
        HoverTarget::ResizeTopLeft | HoverTarget::ResizeBottomRight => IDC_SIZENWSE,
        HoverTarget::ResizeTopRight | HoverTarget::ResizeBottomLeft => IDC_SIZENESW,
        HoverTarget::None => IDC_ARROW,
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => {
            let (hover, is_edit_child) = STATE.with(|s| {
                let mut st = s.borrow_mut();
                let is_edit = st.edit_hwnd != 0 && (wparam as isize) == st.edit_hwnd;
                if is_edit && st.drag_mode == DragMode::None && st.hover != HoverTarget::None {
                    st.hover = HoverTarget::None;
                }
                let h = match st.drag_mode {
                    DragMode::Move => HoverTarget::DragArea,
                    DragMode::Resize(edge) => edge,
                    DragMode::None => st.hover,
                };
                (h, is_edit)
            });
            unsafe {
                let cur_id = if is_edit_child {
                    windows_sys::Win32::UI::WindowsAndMessaging::IDC_IBEAM
                } else {
                    cursor_for_hover(hover)
                };
                let hcur = LoadCursorW(ptr::null_mut(), cur_id);
                SetCursor(hcur);
            }
            1
        }
        WM_RBUTTONUP => {
            let main_hwnd = STATE.with(|s| s.borrow().main_hwnd);
            if main_hwnd != 0 {
                unsafe {
                    PostMessageW(main_hwnd as HWND, WM_OVERLAY_OPEN_SETTINGS, 1, 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam >> 16) & 0xFFFF) as i16 as f32) / scale;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let mut wr = rc;
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                GetClientRect(hwnd, &mut rc);
                GetWindowRect(hwnd, &mut wr);
                GetCursorPos(&mut pt);
            }
            let w_dip = (rc.right - rc.left) as f32 / scale;
            let h_dip = (rc.bottom - rc.top) as f32 / scale;

            let started_drag = STATE.with(|s| {
                let mut st = s.borrow_mut();
                let target = hit_test(w_dip, h_dip, st.lang_badge.len(), st.geom.style, st.show_copy_btn, x, y);
                let mode = match target {
                    HoverTarget::DragArea => DragMode::Move,
                    HoverTarget::ResizeLeft
                    | HoverTarget::ResizeRight
                    | HoverTarget::ResizeTop
                    | HoverTarget::ResizeBottom
                    | HoverTarget::ResizeTopLeft
                    | HoverTarget::ResizeTopRight
                    | HoverTarget::ResizeBottomLeft
                    | HoverTarget::ResizeBottomRight => DragMode::Resize(target),
                    _ => DragMode::None,
                };
                st.drag_mode = mode;
                st.drag_start_cursor = pt;
                st.drag_start_rect = wr;
                st.did_drag_move = false;
                mode != DragMode::None
            });

            if started_drag {
                unsafe {
                    SetCapture(hwnd);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam >> 16) & 0xFFFF) as i16 as f32) / scale;

            let drag_info = STATE.with(|s| {
                let st = s.borrow();
                (
                    st.drag_mode,
                    st.drag_start_cursor,
                    st.drag_start_rect,
                    st.paused,
                    st.edit_hwnd,
                    st.lang_badge.len(),
                    st.geom.style,
                    st.show_copy_btn,
                )
            });

            match drag_info.0 {
                DragMode::Move => {
                    let mut pt = POINT { x: 0, y: 0 };
                    unsafe {
                        GetCursorPos(&mut pt);
                    }
                    let dx = pt.x - drag_info.1.x;
                    let dy = pt.y - drag_info.1.y;
                    let nx = drag_info.2.left + dx;
                    let ny = drag_info.2.top + dy;
                    let w = drag_info.2.right - drag_info.2.left;
                    let h = drag_info.2.bottom - drag_info.2.top;
                    if dx.abs() > 2 || dy.abs() > 2 {
                        STATE.with(|s| s.borrow_mut().did_drag_move = true);
                    }
                    // Pure SetWindowPos without repainting -> 120 FPS zero-lag dragging!
                    unsafe {
                        SetWindowPos(hwnd, HWND_TOPMOST, nx, ny, w, h, SWP_NOACTIVATE);
                    }
                    return 0;
                }
                DragMode::Resize(edge) => {
                    let mut pt = POINT { x: 0, y: 0 };
                    unsafe {
                        GetCursorPos(&mut pt);
                    }
                    let dx = pt.x - drag_info.1.x;
                    let dy = pt.y - drag_info.1.y;
                    let mut left = drag_info.2.left;
                    let mut top = drag_info.2.top;
                    let mut right = drag_info.2.right;
                    let mut bottom = drag_info.2.bottom;
                    let min_w_px = (MIN_WIDTH * scale).round() as i32;
                    let max_w_px = (MAX_WIDTH * scale).round() as i32;
                    let min_h_px = (min_height_for(drag_info.6) * scale).round() as i32;
                    let max_h_px = (MAX_HEIGHT * scale).round() as i32;

                    match edge {
                        HoverTarget::ResizeLeft
                        | HoverTarget::ResizeTopLeft
                        | HoverTarget::ResizeBottomLeft => {
                            let new_w = (right - (left + dx)).clamp(min_w_px, max_w_px);
                            left = right - new_w;
                        }
                        HoverTarget::ResizeRight
                        | HoverTarget::ResizeTopRight
                        | HoverTarget::ResizeBottomRight => {
                            let new_w = ((right + dx) - left).clamp(min_w_px, max_w_px);
                            right = left + new_w;
                        }
                        _ => {}
                    }
                    match edge {
                        HoverTarget::ResizeTop
                        | HoverTarget::ResizeTopLeft
                        | HoverTarget::ResizeTopRight => {
                            let new_h = (bottom - (top + dy)).clamp(min_h_px, max_h_px);
                            top = bottom - new_h;
                        }
                        HoverTarget::ResizeBottom
                        | HoverTarget::ResizeBottomLeft
                        | HoverTarget::ResizeBottomRight => {
                            let new_h = ((bottom + dy) - top).clamp(min_h_px, max_h_px);
                            bottom = top + new_h;
                        }
                        _ => {}
                    }

                    let nw = right - left;
                    let nh = bottom - top;
                    STATE.with(|s| s.borrow_mut().did_drag_move = true);
                    ensure_round_rgn(hwnd, nw, nh);
                    unsafe {
                        SetWindowPos(hwnd, HWND_TOPMOST, left, top, nw, nh, SWP_NOACTIVATE);
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    if drag_info.3 {
                        layout_edit_child(hwnd, nw, nh, drag_info.4, drag_info.5, drag_info.6, drag_info.7);
                    }
                    return 0;
                }
                DragMode::None => {}
            }

            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            unsafe {
                GetClientRect(hwnd, &mut rc);
            }
            let w_dip = (rc.right - rc.left) as f32 / scale;
            let h_dip = (rc.bottom - rc.top) as f32 / scale;
            let changed = STATE.with(|s| {
                let mut st = s.borrow_mut();
                let target = hit_test(w_dip, h_dip, st.lang_badge.len(), st.geom.style, st.show_copy_btn, x, y);
                if st.hover != target {
                    st.hover = target;
                    true
                } else {
                    false
                }
            });
            if changed {
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let scale = dpi_scale(hwnd);
            let was_drag = STATE.with(|s| {
                let st = s.borrow();
                (st.drag_mode, st.did_drag_move, st.main_hwnd, st.target_hwnd)
            });

            if was_drag.0 != DragMode::None {
                unsafe {
                    ReleaseCapture();
                }
                let mut wr = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                unsafe {
                    GetWindowRect(hwnd, &mut wr);
                }
                let w_px = wr.right - wr.left;
                let h_px = wr.bottom - wr.top;
                let work = active_monitor_work_area(was_drag.3);
                let center_x = work.left + ((work.right - work.left) - w_px) / 2;
                let new_offset_x_dip = ((wr.left - center_x) as f32 / scale).round() as i32;
                let new_bottom_dip = (((work.bottom - wr.bottom) as f32) / scale)
                    .round()
                    .max(8.0) as i32;

                STATE.with(|s| {
                    let mut st = s.borrow_mut();
                    if matches!(st.drag_mode, DragMode::Resize(_)) {
                        st.geom.width = Some((w_px as f32 / scale).round() as i32);
                        st.geom.height = Some((h_px as f32 / scale).round() as i32);
                    }
                    st.geom.anchor = OverlayAnchor::BottomCenter;
                    st.geom.offset_x = new_offset_x_dip;
                    st.geom.bottom_margin = new_bottom_dip;
                    st.drag_mode = DragMode::None;
                    st.did_drag_move = false;
                });

                if was_drag.2 != 0 {
                    unsafe {
                        PostMessageW(was_drag.2 as HWND, WM_OVERLAY_GEOM_CHANGED, 0, 0);
                    }
                }
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                return 0;
            }

            let x = ((lparam & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam >> 16) & 0xFFFF) as i16 as f32) / scale;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            unsafe {
                GetClientRect(hwnd, &mut rc);
            }
            let w_dip = (rc.right - rc.left) as f32 / scale;
            let h_dip = (rc.bottom - rc.top) as f32 / scale;
            let (main_hwnd, target, paused) = STATE.with(|s| {
                let st = s.borrow();
                (
                    st.main_hwnd,
                    hit_test(w_dip, h_dip, st.lang_badge.len(), st.geom.style, st.show_copy_btn, x, y),
                    st.paused,
                )
            });

            if main_hwnd != 0 {
                match target {
                    HoverTarget::LangBadge => unsafe {
                        PostMessageW(main_hwnd as HWND, WM_OVERLAY_CYCLE_LANG, 0, 0);
                    },
                    HoverTarget::PauseResumeBtn => unsafe {
                        PostMessageW(main_hwnd as HWND, WM_OVERLAY_PAUSE_RESUME, 0, 0);
                    },
                    HoverTarget::CopyBtn => unsafe {
                        PostMessageW(main_hwnd as HWND, WM_OVERLAY_COPY, 0, 0);
                    },
                    HoverTarget::TextArea if !paused => unsafe {
                        PostMessageW(main_hwnd as HWND, WM_OVERLAY_PAUSE_RESUME, 0, 0);
                    },
                    HoverTarget::InsertBtn => unsafe {
                        PostMessageW(main_hwnd as HWND, WM_OVERLAY_INSERT, 0, 0);
                    },
                    HoverTarget::CancelBtn => unsafe {
                        PostMessageW(main_hwnd as HWND, WM_OVERLAY_CANCEL, 0, 0);
                    },
                    HoverTarget::SettingsBtn => unsafe {
                        PostMessageW(main_hwnd as HWND, WM_OVERLAY_OPEN_SETTINGS, 0, 0);
                    },
                    _ => {}
                }
            }
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
            let (brush, bg_rgb, text_rgb) = STATE.with(|s| {
                let st = s.borrow();
                (st.edit_bg_brush, st.bg_rgb_eff, st.text_rgb_eff)
            });
            unsafe {
                SetTextColor(hdc, rgb(text_rgb.0, text_rgb.1, text_rgb.2));
                SetBkColor(hdc, rgb(bg_rgb.0, bg_rgb.1, bg_rgb.2));
            }
            brush as LRESULT
        }
        WM_PAINT => {
            unsafe { paint_overlay_d2d(hwnd) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn status_visuals(
    ui_lang: UiLanguage,
    paused: bool,
    finalizing: bool,
    prefix: &str,
    committed: &str,
    partial: &str,
) -> (&'static str, windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F, windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F, bool) {
    let t = i18n::tr(ui_lang);
    if paused {
        (t.status_paused, rgba(245, 166, 35, 0.25), rgba(245, 166, 35, 1.0), false)
    } else if finalizing {
        (t.status_finalizing, rgba(96, 165, 250, 0.25), rgba(96, 165, 250, 1.0), true)
    } else if !partial.trim().is_empty() {
        (t.status_refining, rgba(96, 165, 250, 0.25), rgba(96, 165, 250, 1.0), true)
    } else if !committed.trim().is_empty() || !prefix.trim().is_empty() {
        (t.status_ready, rgba(74, 222, 128, 0.22), rgba(74, 222, 128, 1.0), false)
    } else {
        (t.status_listening, rgba(239, 68, 68, 0.28), rgba(239, 68, 68, 1.0), true)
    }
}

unsafe fn paint_overlay_d2d(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_null() {
        return;
    }

    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let w_px = (rc.right - rc.left).max(1) as u32;
    let h_px = (rc.bottom - rc.top).max(1) as u32;
    let scale = dpi_scale(hwnd);
    let w = w_px as f32 / scale;
    let h = h_px as f32 / scale;

    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let paused = st.paused;
        let finalizing = st.finalizing;
        let prefix = st.prefix.clone();
        let committed = st.committed.clone();
        let partial = st.partial.clone();
        let lang_badge = st.lang_badge.clone();
        let rms = st.rms;
        let tick = st.tick;
        let hover = st.hover;
        let style = st.geom.style;
        let show_copy = st.show_copy_btn;
        let ui_lang = st.ui_lang;
        let pal = st.palette;
        let look = st.look;
        let bg_col = rgba(st.bg_rgb_eff.0, st.bg_rgb_eff.1, st.bg_rgb_eff.2, 1.0);
        let text_main_col = rgba(st.text_rgb_eff.0, st.text_rgb_eff.1, st.text_rgb_eff.2, 1.0);
        let t = i18n::tr(ui_lang);

        let Some(gfx) = st.gfx.as_mut() else {
            return;
        };

        if gfx.rt.is_none() {
            gfx.rt = gfx.d2d.create_hwnd_target(hwnd as isize, w_px, h_px).ok();
            gfx.rt_w = w_px;
            gfx.rt_h = h_px;
        }
        let Some(rt) = gfx.rt.as_ref() else {
            return;
        };

        unsafe {
            if gfx.rt_w != w_px || gfx.rt_h != h_px {
                let _ = rt.Resize(&D2D_SIZE_U {
                    width: w_px,
                    height: h_px,
                });
                gfx.rt_w = w_px;
                gfx.rt_h = h_px;
            }
            rt.SetDpi(96.0 * scale, 96.0 * scale);
            rt.BeginDraw();
            rt.Clear(Some(&bg_col));

            let layout = compute_layout(w, h, lang_badge.len(), style, show_copy);

            let corner_r = look.corners.radius_dip();
            let border_opt = if paused {
                Some((pal.accent, 1.2))
            } else {
                match look.border {
                    OverlayBorderStyle::Subtle => Some((pal.border, 1.0)),
                    OverlayBorderStyle::Accent => Some((pal.accent, 1.25)),
                    OverlayBorderStyle::None => None,
                }
            };
            if let Some((border_col, border_w)) = border_opt {
                stroke_round_rect(
                    rt,
                    rect_f(0.5, 0.5, w - 0.5, h - 0.5),
                    corner_r,
                    border_w,
                    border_col,
                );
            }

            if let Some(div_y) = layout.divider_y {
                if let Some(b) = brush(rt, pal.divider) {
                    rt.DrawLine(pt_f(14.0, div_y), pt_f(w - 14.0, div_y), &b, 1.0, None);
                }
            }

            let (status_label, glow_col, dot_col, should_pulse) =
                status_visuals(ui_lang, paused, finalizing, &prefix, &committed, &partial);
            let pulse = if should_pulse {
                ((tick as f32 * 0.25).sin() * 0.5 + 0.5).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let boost = if paused { 0.0 } else { (rms * 14.0).clamp(0.0, 3.0) };

            match look.indicator {
                OverlayIndicator::Dot => {
                    let glow_r = 5.5 + boost + pulse * 1.8;
                    if let Some(gb) = brush(rt, glow_col) {
                        let e = D2D1_ELLIPSE {
                            point: pt_f(layout.dot_cx, layout.dot_cy),
                            radiusX: glow_r,
                            radiusY: glow_r,
                        };
                        rt.FillEllipse(&e, &gb);
                    }
                    if let Some(db) = brush(rt, dot_col) {
                        let e = D2D1_ELLIPSE {
                            point: pt_f(layout.dot_cx, layout.dot_cy),
                            radiusX: 3.4,
                            radiusY: 3.4,
                        };
                        rt.FillEllipse(&e, &db);
                    }
                }
                OverlayIndicator::Wave => {
                    let base_x = layout.dot_cx - 5.5;
                    let amp = if paused { 0.15 } else { (0.25 + rms * 4.5 + pulse * 0.25).clamp(0.2, 1.0) };
                    for i in 0..4 {
                        let phase = (tick as f32 * 0.35 + (i as f32) * 1.35).sin() * 0.5 + 0.5;
                        let bh = (3.5 + amp * (4.0 + phase * 6.5)).clamp(3.0, 14.0);
                        let bx = base_x + (i as f32) * 3.4;
                        fill_round_rect(
                            rt,
                            rect_f(bx, layout.dot_cy - bh * 0.5, bx + 2.1, layout.dot_cy + bh * 0.5),
                            1.0,
                            dot_col,
                        );
                    }
                }
            }

            if let Some(src) = layout.status_rc {
                draw_text(rt, status_label, &gfx.fmt_status, src, dot_col);
            }

            let lang_bg = if hover == HoverTarget::LangBadge {
                pal.accent_soft
            } else {
                pal.surface
            };
            fill_round_rect(rt, layout.lang_rc, 6.0, lang_bg);
            draw_text(
                rt,
                &lang_badge,
                &gfx.fmt_badge,
                layout.lang_rc,
                if hover == HoverTarget::LangBadge {
                    pal.accent
                } else {
                    pal.text_secondary
                },
            );

            if !paused {
                let combined = combine_all(&prefix, &committed, &partial);
                if combined.is_empty() {
                    let placeholder = if finalizing {
                        t.placeholder_processing
                    } else {
                        t.placeholder_speak
                    };
                    let fmt = if style == OverlayStyle::Card {
                        &gfx.fmt_text
                    } else {
                        &gfx.fmt_text_single
                    };
                    draw_text(rt, placeholder, fmt, layout.text_rc, pal.text_muted);
                } else {
                    let avail_w = (layout.text_rc.right - layout.text_rc.left).max(40.0);
                    let avail_h = (layout.text_rc.bottom - layout.text_rc.top).max(20.0);

                    let mut shown = combined;
                    let (_, mut th) = gfx.d2d.measure_text(&shown, &gfx.fmt_text, avail_w, 1000.0);
                    if th > avail_h {
                        let break_positions: Vec<usize> = shown
                            .char_indices()
                            .filter(|&(_, c)| c == ' ' || c == '\n')
                            .map(|(idx, c)| idx + c.len_utf8())
                            .collect();
                        for &pos in &break_positions {
                            if pos >= shown.len() {
                                break;
                            }
                            let cand = format!("… {}", &shown[pos..]);
                            let (_, ch) = gfx.d2d.measure_text(&cand, &gfx.fmt_text, avail_w, 1000.0);
                            if ch <= avail_h {
                                shown = cand;
                                th = ch.min(avail_h);
                                break;
                            }
                        }
                    }

                    let text_col = if !partial.trim().is_empty() {
                        pal.text_secondary
                    } else {
                        text_main_col
                    };

                    let has_newline = shown.contains('\n');
                    if style == OverlayStyle::Compact && !has_newline && th <= 23.0 {
                        draw_text(rt, &shown, &gfx.fmt_text_single, layout.text_rc, text_col);
                    } else {
                        draw_text(rt, &shown, &gfx.fmt_text, layout.text_rc, text_col);
                    }
                }
            } else {
                let frame = rect_f(
                    layout.text_rc.left - 5.0,
                    layout.text_rc.top - 3.0,
                    layout.text_rc.right + 5.0,
                    layout.text_rc.bottom + 2.0,
                );
                stroke_round_rect(rt, frame, 7.0, 1.0, pal.accent);
            }

            let stroke = &gfx.d2d.round_stroke;
            let factory = &gfx.d2d.factory;

            if hover == HoverTarget::PauseResumeBtn {
                fill_round_rect(rt, layout.pause_rc, 7.0, pal.surface_hover);
            }
            let pcx = (layout.pause_rc.left + layout.pause_rc.right) * 0.5;
            let pcy = (layout.pause_rc.top + layout.pause_rc.bottom) * 0.5;
            if paused {
                draw_icon_play(rt, factory, pcx, pcy, 6.2, rgba(245, 166, 35, 1.0));
            } else {
                let col = if hover == HoverTarget::PauseResumeBtn {
                    pal.text
                } else {
                    pal.text_muted
                };
                draw_icon_pause(rt, stroke, pcx, pcy, 5.8, col);
            }

            if let Some(copy_rc) = layout.copy_rc {
                if hover == HoverTarget::CopyBtn {
                    fill_round_rect(rt, copy_rc, 7.0, pal.surface_hover);
                }
                let kcx = (copy_rc.left + copy_rc.right) * 0.5;
                let kcy = (copy_rc.top + copy_rc.bottom) * 0.5;
                draw_icon_copy(
                    rt,
                    stroke,
                    kcx,
                    kcy,
                    5.8,
                    if hover == HoverTarget::CopyBtn {
                        pal.accent
                    } else {
                        pal.text_muted
                    },
                );
            }

            if hover == HoverTarget::InsertBtn {
                fill_round_rect(rt, layout.insert_rc, 7.0, pal.accent);
            } else if paused {
                fill_round_rect(rt, layout.insert_rc, 7.0, pal.accent_soft);
            }
            let icx = (layout.insert_rc.left + layout.insert_rc.right) * 0.5;
            let icy = (layout.insert_rc.top + layout.insert_rc.bottom) * 0.5;
            draw_icon_check(
                rt,
                stroke,
                icx,
                icy,
                6.2,
                if hover == HoverTarget::InsertBtn {
                    rgba(255, 255, 255, 1.0)
                } else {
                    pal.accent
                },
            );

            if hover == HoverTarget::CancelBtn {
                fill_round_rect(rt, layout.cancel_rc, 7.0, rgba(220, 38, 38, 0.22));
            }
            let ccx = (layout.cancel_rc.left + layout.cancel_rc.right) * 0.5;
            let ccy = (layout.cancel_rc.top + layout.cancel_rc.bottom) * 0.5;
            draw_icon_close(
                rt,
                stroke,
                ccx,
                ccy,
                5.8,
                if hover == HoverTarget::CancelBtn {
                    rgba(239, 68, 68, 1.0)
                } else {
                    pal.text_muted
                },
            );

            if hover == HoverTarget::SettingsBtn {
                fill_round_rect(rt, layout.settings_rc, 7.0, pal.surface_hover);
            }
            let scx = (layout.settings_rc.left + layout.settings_rc.right) * 0.5;
            let scy = (layout.settings_rc.top + layout.settings_rc.bottom) * 0.5;
            draw_icon_settings(
                rt,
                stroke,
                scx,
                scy,
                6.2,
                if hover == HoverTarget::SettingsBtn {
                    pal.accent
                } else {
                    pal.text_muted
                },
            );

            if rt.EndDraw(None, None).is_err() {
                gfx.rt = None;
            }
        }
    });

    unsafe {
        EndPaint(hwnd, &ps);
    }
}
