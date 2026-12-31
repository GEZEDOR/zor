use crate::config::{
    AccentColor, ActivationMode, AppConfig, AppTargetBinding, CustomHotkey, LanguageMode,
    OverlayAnchor, OverlayBgMode, OverlayBorderStyle, OverlayCorners, OverlayGeometry,
    OverlayIndicator, OverlayStyle, PasteMethod, PunctuationMode, ThemeMode, UiLanguage,
};
use crate::d2d::{
    D2dEngine, WEIGHT_MEDIUM, WEIGHT_NORMAL, WEIGHT_SEMIBOLD, brush, draw_icon_check,
    draw_icon_close, draw_icon_copy, draw_icon_history, draw_icon_home, draw_icon_mic,
    draw_icon_palette, draw_icon_settings, draw_icon_star, draw_monitor_preview,
    draw_style_preview, draw_text, draw_toggle_switch, fill_round_rect, pt_f, rect_f, rgba,
    stroke_round_rect,
};
use crate::history::HistoryStore;
use crate::i18n;
use crate::paste::{RunningWindow, list_open_windows};
use crate::theme::{ThemePalette, accent_rgb};
use std::cell::RefCell;
use std::ptr;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{D2D1_ELLIPSE, ID2D1HwndRenderTarget};
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DeleteObject, EndPaint, FF_SWISS, FW_MEDIUM, GetMonitorInfoW,
    InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, SetBkColor, SetTextColor, UpdateWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, EN_CHANGE, ES_AUTOHSCROLL,
    GetClientRect, GetCursorPos, GetWindowTextLengthW, GetWindowTextW, HICON, IDC_ARROW, IDC_HAND,
    KillTimer, LoadCursorW, PostMessageW, RegisterClassExW, SW_HIDE, SW_SHOW, SWP_NOACTIVATE,
    SendMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW,
    ShowWindow, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WM_SETICON, WM_TIMER, WM_USER, WNDCLASSEXW,
    WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP,
};

pub const WM_SETTINGS_CONFIG_CHANGED: u32 = WM_USER + 40;
pub const WM_SETTINGS_HISTORY_COPY: u32 = WM_USER + 41;
pub const WM_SETTINGS_HISTORY_CLEAR: u32 = WM_USER + 43;
pub const WM_SETTINGS_RECORD_HOTKEY: u32 = WM_USER + 44;
pub const WM_SETTINGS_START_UPDATE: u32 = WM_USER + 45;

const WIN_W_DIP: f32 = 810.0;
const WIN_H_DIP: f32 = 640.0;
const SIDEBAR_W: f32 = 178.0;
const SEARCH_EDIT_ID: usize = 3001;
const KEYWORDS_EDIT_ID: usize = 3002;
const TOAST_TIMER_ID: usize = 77;
const UPDATE_ANIM_TIMER_ID: usize = 78;

const PALETTE_COLORS: &[(u8, u8, u8)] = &[
    (139, 92, 246),
    (124, 58, 237),
    (168, 85, 247),
    (192, 132, 252),
    (99, 102, 241),
    (129, 140, 248),
    (59, 130, 246),
    (37, 99, 235),
    (14, 165, 233),
    (6, 182, 212),
    (20, 184, 166),
    (45, 212, 191),
    (16, 185, 129),
    (34, 197, 94),
    (132, 204, 22),
    (234, 179, 8),
    (245, 158, 11),
    (249, 115, 22),
    (239, 68, 68),
    (244, 63, 94),
    (236, 72, 153),
    (217, 70, 239),
    (148, 163, 184),
    (226, 232, 240),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Overview = 0,
    General = 1,
    Panel = 2,
    Personalization = 3,
    Commands = 4,
    History = 5,
}

#[derive(Clone, Debug, PartialEq)]
enum HitAction {
    None,
    Tab(SettingsTab),
    GoToTab(SettingsTab),
    UiLang(UiLanguage),
    Theme(ThemeMode),
    Accent(AccentColor),
    TogglePalettePopover,
    ToggleBgPalettePopover,
    PickPopoverColor(u8, u8, u8),
    PickBgPopoverColor(u8, u8, u8),
    OverlayBg(OverlayBgMode),
    OverlayOpacity(u8),
    OverlayBorder(OverlayBorderStyle),
    OverlayFontSize(u8),
    OverlayCorners(OverlayCorners),
    OverlayIndicator(OverlayIndicator),
    Mode(ActivationMode),
    Lang(LanguageMode),
    Punct(PunctuationMode),
    Paste(PasteMethod),
    RecordHotkey,
    RecordSecondaryHotkey,
    ClearSecondaryHotkey,
    ToggleAutoCap,
    ToggleConfirm,
    ToggleCopyBtn,
    ToggleCtrlC,
    ToggleAutostart,
    ToggleAutoUpdates,
    TriggerUpdate,
    ToggleSaveHistory,
    HistoryLimit(usize),
    EditSearch,
    ToggleVoiceSend,
    ToggleVoiceSendEnter,
    EditKeywords,
    OpenWindowPicker,
    PickRunningWindow(usize),
    RecordTargetHotkey(usize),
    ToggleTargetEnter(usize),
    ToggleTargetReturn(usize),
    RemoveTarget(usize),
    Anchor(OverlayAnchor),
    Style(OverlayStyle),
    ResetPanel,
    ResetAllDefaults,
    ClearHistory,
    ToggleExpandHistory(usize),
    PinHistory(usize),
    CopyHistory(usize),
    DeleteHistory(usize),
    VersionBadge,
}

struct HitBox {
    rc: D2D_RECT_F,
    action: HitAction,
}

struct SettingsGfx {
    d2d: D2dEngine,
    rt: Option<ID2D1HwndRenderTarget>,
    rt_w: u32,
    rt_h: u32,
    fmt_brand: IDWriteTextFormat,
    fmt_title: IDWriteTextFormat,
    fmt_nav: IDWriteTextFormat,
    fmt_card_title: IDWriteTextFormat,
    fmt_card_wrap: IDWriteTextFormat,
    fmt_card_desc: IDWriteTextFormat,
    fmt_btn: IDWriteTextFormat,
    fmt_small: IDWriteTextFormat,
    fmt_small_center: IDWriteTextFormat,
    fmt_empty: IDWriteTextFormat,
}

struct SettingsState {
    main_hwnd: isize,
    hwnd: isize,
    visible: bool,
    tab: SettingsTab,
    config: AppConfig,
    history: HistoryStore,
    recording_hotkey: bool,
    recording_secondary: bool,
    recording_target_idx: Option<usize>,
    editing_keywords: bool,
    editing_search: bool,
    palette_open: bool,
    bg_palette_open: bool,
    picking_window: bool,
    open_windows: Vec<RunningWindow>,
    search_query: String,
    search_hwnd: isize,
    keywords_hwnd: isize,
    search_font: isize,
    search_bg_brush: isize,
    palette: ThemePalette,
    scroll_y: f32,
    max_scroll_y: f32,
    expanded_hist_id: Option<u64>,
    copied_hist_id: Option<u64>,
    hover: HitAction,
    hitboxes: Vec<HitBox>,
    popover_rect: Option<D2D_RECT_F>,
    toast_text: Option<String>,
    pending_history_text: String,
    autostart_enabled: bool,
    available_update: Option<String>,
    updating: bool,
    update_anim_tick: u8,
    gfx: Option<SettingsGfx>,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            main_hwnd: 0,
            hwnd: 0,
            visible: false,
            tab: SettingsTab::Overview,
            config: AppConfig::default(),
            history: HistoryStore::default(),
            recording_hotkey: false,
            recording_secondary: false,
            recording_target_idx: None,
            editing_keywords: false,
            editing_search: false,
            palette_open: false,
            bg_palette_open: false,
            picking_window: false,
            open_windows: Vec::new(),
            search_query: String::new(),
            search_hwnd: 0,
            keywords_hwnd: 0,
            search_font: 0,
            search_bg_brush: 0,
            palette: ThemePalette::resolve(ThemeMode::Dark, AccentColor::Purple),
            scroll_y: 0.0,
            max_scroll_y: 0.0,
            expanded_hist_id: None,
            copied_hist_id: None,
            hover: HitAction::None,
            hitboxes: Vec::new(),
            popover_rect: None,
            toast_text: None,
            pending_history_text: String::new(),
            autostart_enabled: false,
            available_update: None,
            updating: false,
            update_anim_tick: 0,
            gfx: None,
        }
    }
}

thread_local! {
    static SSTATE: RefCell<SettingsState> = RefCell::new(SettingsState::default());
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

fn pt_in(rc: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn apply_titlebar_theme(hwnd: HWND, is_dark: bool) {
    let dark: i32 = if is_dark { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const _ as *const _,
            std::mem::size_of_val(&dark) as u32,
        );
    }
}

fn refresh_search_brush(theme: ThemeMode, accent: AccentColor) {
    let pal = ThemePalette::resolve(theme, accent);
    let new_brush =
        unsafe { CreateSolidBrush(rgb(pal.input_bg_rgb.0, pal.input_bg_rgb.1, pal.input_bg_rgb.2)) };
    SSTATE.with(|s| {
        let mut st = s.borrow_mut();
        let old = st.search_bg_brush;
        st.search_bg_brush = new_brush as isize;
        if old != 0 {
            unsafe {
                DeleteObject(old as _);
            }
        }
    });
}

fn show_toast(hwnd: HWND, text: &str) {
    SSTATE.with(|s| {
        s.borrow_mut().toast_text = Some(text.to_string());
    });
    unsafe {
        SetTimer(hwnd, TOAST_TIMER_ID, 2200, None);
        InvalidateRect(hwnd, ptr::null(), 0);
        UpdateWindow(hwnd);
    }
}

pub struct SettingsWindow {
    pub hwnd: HWND,
}

impl SettingsWindow {
    pub fn create(
        main_hwnd: HWND,
        config: AppConfig,
        history: HistoryStore,
        icon_sm: HICON,
        icon_big: HICON,
    ) -> Result<Self, String> {
        let d2d = D2dEngine::new()?;
        let fmt_brand = d2d.text_format(17.0, WEIGHT_SEMIBOLD, false, true, false)?;
        let fmt_title = d2d.text_format(20.0, WEIGHT_SEMIBOLD, false, true, false)?;
        let fmt_nav = d2d.text_format(13.0, WEIGHT_MEDIUM, false, true, false)?;
        let fmt_card_title = d2d.text_format(13.5, WEIGHT_MEDIUM, false, true, false)?;
        let fmt_card_wrap = d2d.text_format(13.0, WEIGHT_NORMAL, false, false, true)?;
        let fmt_card_desc = d2d.text_format(11.5, WEIGHT_NORMAL, false, true, false)?;
        let fmt_btn = d2d.text_format(12.0, WEIGHT_MEDIUM, true, true, false)?;
        let fmt_small = d2d.text_format(11.5, WEIGHT_NORMAL, false, true, false)?;
        let fmt_small_center = d2d.text_format(11.0, WEIGHT_MEDIUM, true, true, false)?;
        let fmt_empty = d2d.text_format(16.5, WEIGHT_MEDIUM, true, true, false)?;

        unsafe {
            let hinstance = GetModuleHandleW(ptr::null());
            let class_name = to_wide("ZorSettingsClass");
            let arrow = LoadCursorW(ptr::null_mut(), IDC_ARROW);

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(settings_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: icon_big,
                hCursor: arrow,
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: icon_sm,
            };
            RegisterClassExW(&wc);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                to_wide("ZOR").as_ptr(),
                WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
                100,
                100,
                WIN_W_DIP as i32,
                WIN_H_DIP as i32,
                ptr::null_mut(),
                ptr::null_mut(),
                hinstance,
                ptr::null(),
            );

            if hwnd.is_null() {
                return Err("Не удалось создать окно настроек".to_string());
            }

            let pal = ThemePalette::resolve(config.theme, config.accent);
            apply_titlebar_theme(hwnd, pal.is_dark);

            let scale = dpi_scale(hwnd);
            let search_hwnd = CreateWindowExW(
                0,
                to_wide("EDIT").as_ptr(),
                to_wide("").as_ptr(),
                WS_CHILD | WS_TABSTOP | (ES_AUTOHSCROLL as u32),
                ((SIDEBAR_W + 28.0) * scale) as i32,
                (150.0 * scale) as i32,
                (380.0 * scale) as i32,
                (22.0 * scale) as i32,
                hwnd,
                SEARCH_EDIT_ID as _,
                hinstance,
                ptr::null(),
            );

            let keywords_hwnd = CreateWindowExW(
                0,
                to_wide("EDIT").as_ptr(),
                to_wide(&config.voice_send_words).as_ptr(),
                WS_CHILD | WS_TABSTOP | (ES_AUTOHSCROLL as u32),
                ((SIDEBAR_W + 28.0) * scale) as i32,
                (206.0 * scale) as i32,
                (480.0 * scale) as i32,
                (22.0 * scale) as i32,
                hwnd,
                KEYWORDS_EDIT_ID as _,
                hinstance,
                ptr::null(),
            );

            let font_name = to_wide("Segoe UI");
            let search_font = CreateFontW(
                -(13.5 * scale).round() as i32,
                0,
                0,
                0,
                FW_MEDIUM as i32,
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
            let search_bg_brush = CreateSolidBrush(rgb(
                pal.input_bg_rgb.0,
                pal.input_bg_rgb.1,
                pal.input_bg_rgb.2,
            ));
            if !search_hwnd.is_null() {
                SendMessageW(search_hwnd, WM_SETFONT, search_font as WPARAM, 1);
            }
            if !keywords_hwnd.is_null() {
                SendMessageW(keywords_hwnd, WM_SETFONT, search_font as WPARAM, 1);
            }

            let init_pal = ThemePalette::resolve(config.theme, config.accent);
            SSTATE.with(|s| {
                let mut st = s.borrow_mut();
                st.main_hwnd = main_hwnd as isize;
                st.hwnd = hwnd as isize;
                st.config = config;
                st.history = history;
                st.search_hwnd = search_hwnd as isize;
                st.keywords_hwnd = keywords_hwnd as isize;
                st.search_font = search_font as isize;
                st.palette = init_pal;
                st.autostart_enabled = crate::system::is_autostart_enabled();
                st.search_bg_brush = search_bg_brush as isize;
                st.gfx = Some(SettingsGfx {
                    d2d,
                    rt: None,
                    rt_w: 0,
                    rt_h: 0,
                    fmt_brand,
                    fmt_title,
                    fmt_nav,
                    fmt_card_title,
                    fmt_card_wrap,
                    fmt_card_desc,
                    fmt_btn,
                    fmt_small,
                    fmt_small_center,
                    fmt_empty,
                });
            });

            Ok(Self { hwnd })
        }
    }

    pub fn set_icons(&self, icon_sm: HICON, icon_big: HICON) {
        unsafe {
            SendMessageW(self.hwnd, WM_SETICON, 0, icon_sm as isize);
            SendMessageW(self.hwnd, WM_SETICON, 1, icon_big as isize);
        }
    }

    pub fn open(&self, tab: SettingsTab, config: &AppConfig, history: &HistoryStore) {
        let pal = ThemePalette::resolve(config.theme, config.accent);
        apply_titlebar_theme(self.hwnd, pal.is_dark);
        refresh_search_brush(config.theme, config.accent);

        SSTATE.with(|s| {
            let mut st = s.borrow_mut();
            st.tab = tab;
            st.config = config.clone();
            st.history = history.clone();
            st.visible = true;
            st.recording_hotkey = false;
            st.recording_secondary = false;
            st.recording_target_idx = None;
            st.palette_open = false;
            st.picking_window = false;
            st.scroll_y = 0.0;
        });

        let scale = dpi_scale(self.hwnd);
        let w_px = (WIN_W_DIP * scale).round() as i32;
        let h_px = (WIN_H_DIP * scale).round() as i32;

        let (x, y) = unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
                let work = mi.rcWork;
                (
                    work.left + ((work.right - work.left) - w_px) / 2,
                    work.top + ((work.bottom - work.top) - h_px) / 2,
                )
            } else {
                (160, 120)
            }
        };

        unsafe {
            if windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(self.hwnd) != 0 {
                ShowWindow(self.hwnd, windows_sys::Win32::UI::WindowsAndMessaging::SW_RESTORE);
            }
            SetWindowPos(self.hwnd, ptr::null_mut(), x, y, w_px, h_px, 0);
            ShowWindow(self.hwnd, SW_SHOW);
            SetForegroundWindow(self.hwnd);
            sync_child_edits(self.hwnd);
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    pub fn set_recording_hotkey(&self, recording: bool) {
        let vis = SSTATE.with(|s| {
            let mut st = s.borrow_mut();
            st.recording_hotkey = recording;
            if !recording {
                st.recording_secondary = false;
                st.recording_target_idx = None;
            }
            st.visible
        });
        if vis {
            unsafe {
                InvalidateRect(self.hwnd, ptr::null(), 0);
                UpdateWindow(self.hwnd);
            }
        }
    }

    pub fn notify_toast(&self, text: &str) {
        let vis = SSTATE.with(|s| s.borrow().visible);
        if vis {
            show_toast(self.hwnd, text);
        }
    }

    pub fn set_update_available(&self, version: Option<String>) {
        let vis = SSTATE.with(|s| {
            let mut st = s.borrow_mut();
            st.available_update = version;
            st.visible
        });
        if vis {
            unsafe {
                InvalidateRect(self.hwnd, ptr::null(), 0);
            }
        }
    }

    pub fn is_visible(&self) -> bool {
        SSTATE.with(|s| s.borrow().visible)
    }

    pub fn set_updating(&self, updating: bool) {
        let vis = SSTATE.with(|s| {
            let mut st = s.borrow_mut();
            st.updating = updating;
            if updating {
                st.update_anim_tick = 0;
            }
            st.visible
        });
        unsafe {
            if updating {
                SetTimer(self.hwnd, UPDATE_ANIM_TIMER_ID, 380, None);
            } else {
                KillTimer(self.hwnd, UPDATE_ANIM_TIMER_ID);
            }
            if vis {
                InvalidateRect(self.hwnd, ptr::null(), 0);
            }
        }
    }

    pub fn recording_target_index(&self) -> Option<usize> {
        SSTATE.with(|s| s.borrow().recording_target_idx)
    }

    pub fn is_recording_secondary(&self) -> bool {
        SSTATE.with(|s| s.borrow().recording_secondary)
    }

    pub fn sync_data(&self, config: &AppConfig, history: &HistoryStore) {
        let pal = ThemePalette::resolve(config.theme, config.accent);
        apply_titlebar_theme(self.hwnd, pal.is_dark);
        refresh_search_brush(config.theme, config.accent);

        let vis = SSTATE.with(|s| {
            let mut st = s.borrow_mut();
            st.config = config.clone();
            st.history = history.clone();
            st.palette = pal;
            st.recording_hotkey = false;
            st.recording_secondary = false;
            st.recording_target_idx = None;
            st.visible
        });
        if vis {
            unsafe {
                InvalidateRect(self.hwnd, ptr::null(), 0);
            }
        }
    }

    pub fn shutdown(&self) {
        SSTATE.with(|s| {
            let mut st = s.borrow_mut();
            st.gfx = None;
            st.visible = false;
            if st.search_bg_brush != 0 {
                unsafe {
                    DeleteObject(st.search_bg_brush as _);
                }
                st.search_bg_brush = 0;
            }
            if st.search_font != 0 {
                unsafe {
                    DeleteObject(st.search_font as _);
                }
                st.search_font = 0;
            }
        });
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.hwnd);
        }
    }

    pub fn take_config(&self) -> AppConfig {
        SSTATE.with(|s| s.borrow().config.clone())
    }

    pub fn take_pending_history_text(&self) -> String {
        SSTATE.with(|s| std::mem::take(&mut s.borrow_mut().pending_history_text))
    }
}

unsafe fn sync_child_edits(hwnd: HWND) {
    let (tab, search_hwnd, keywords_hwnd, kw_text, scroll_y, editing_kw, editing_srch) = SSTATE.with(|s| {
        let st = s.borrow();
        (
            st.tab,
            st.search_hwnd,
            st.keywords_hwnd,
            st.config.voice_send_words.clone(),
            st.scroll_y,
            st.editing_keywords,
            st.editing_search,
        )
    });
    let scale = dpi_scale(hwnd);
    let content_left = SIDEBAR_W + 24.0;
    unsafe {
        if search_hwnd != 0 {
            if tab == SettingsTab::History && editing_srch {
                SetWindowPos(
                    search_hwnd as HWND,
                    ptr::null_mut(),
                    ((content_left + 10.0) * scale).round() as i32,
                    (152.0 * scale).round() as i32,
                    (460.0 * scale).round() as i32,
                    (22.0 * scale).round() as i32,
                    SWP_NOACTIVATE,
                );
                ShowWindow(search_hwnd as HWND, SW_SHOW);
                windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(search_hwnd as HWND);
            } else {
                ShowWindow(search_hwnd as HWND, SW_HIDE);
            }
        }
        if keywords_hwnd != 0 {
            if tab == SettingsTab::Commands && editing_kw {
                SetWindowTextW(keywords_hwnd as HWND, to_wide(&kw_text).as_ptr());
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(hwnd, &mut rc);
                let w_dip = (rc.right - rc.left) as f32 / scale;
                let cx1 = w_dip - 24.0;
                let y_dip = 160.0 - scroll_y;
                if y_dip >= 70.0 {
                    SetWindowPos(
                        keywords_hwnd as HWND,
                        ptr::null_mut(),
                        ((cx1 - 226.0) * scale).round() as i32,
                        (y_dip * scale).round() as i32,
                        (204.0 * scale).round() as i32,
                        (20.0 * scale).round() as i32,
                        SWP_NOACTIVATE,
                    );
                    ShowWindow(keywords_hwnd as HWND, SW_SHOW);
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(keywords_hwnd as HWND);
                } else {
                    ShowWindow(keywords_hwnd as HWND, SW_HIDE);
                }
            } else {
                ShowWindow(keywords_hwnd as HWND, SW_HIDE);
            }
        }
    }
}

fn read_edit_text(edit_hwnd: isize) -> String {
    if edit_hwnd == 0 {
        return String::new();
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

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            SSTATE.with(|s| {
                let mut st = s.borrow_mut();
                st.visible = false;
                st.recording_hotkey = false;
                st.recording_secondary = false;
                st.editing_keywords = false;
                st.editing_search = false;
                st.palette_open = false;
            });
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_TIMER => {
            if wparam == TOAST_TIMER_ID {
                unsafe {
                    KillTimer(hwnd, TOAST_TIMER_ID);
                }
                SSTATE.with(|s| {
                    let mut st = s.borrow_mut();
                    st.toast_text = None;
                    st.copied_hist_id = None;
                });
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            } else if wparam == UPDATE_ANIM_TIMER_ID {
                let keep = SSTATE.with(|s| {
                    let mut st = s.borrow_mut();
                    if st.updating {
                        st.update_anim_tick = (st.update_anim_tick + 1) % 3;
                        true
                    } else {
                        false
                    }
                });
                unsafe {
                    if !keep {
                        KillTimer(hwnd, UPDATE_ANIM_TIMER_ID);
                    }
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => {
            let is_hover = SSTATE.with(|s| s.borrow().hover != HitAction::None);
            unsafe {
                let hcur = LoadCursorW(ptr::null_mut(), if is_hover { IDC_HAND } else { IDC_ARROW });
                SetCursor(hcur);
            }
            1
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if id == SEARCH_EDIT_ID && code == EN_CHANGE {
                SSTATE.with(|s| {
                    let mut st = s.borrow_mut();
                    st.search_query = read_edit_text(st.search_hwnd);
                    st.scroll_y = 0.0;
                });
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            } else if id == SEARCH_EDIT_ID && code == 0x0200 /* EN_KILLFOCUS */ {
                SSTATE.with(|s| {
                    s.borrow_mut().editing_search = false;
                });
                unsafe {
                    sync_child_edits(hwnd);
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            } else if id == KEYWORDS_EDIT_ID && code == EN_CHANGE {
                let main_hwnd = SSTATE.with(|s| {
                    let mut st = s.borrow_mut();
                    st.config.voice_send_words = read_edit_text(st.keywords_hwnd);
                    st.main_hwnd
                });
                if main_hwnd != 0 {
                    unsafe {
                        PostMessageW(main_hwnd as HWND, WM_SETTINGS_CONFIG_CHANGED, 0, 0);
                    }
                }
            } else if id == KEYWORDS_EDIT_ID && code == 0x0200 /* EN_KILLFOCUS */ {
                SSTATE.with(|s| {
                    s.borrow_mut().editing_keywords = false;
                });
                unsafe {
                    sync_child_edits(hwnd);
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16;
            let changed = SSTATE.with(|s| {
                let mut st = s.borrow_mut();
                if st.palette_open || st.max_scroll_y <= 0.0 {
                    return false;
                }
                let step = if delta > 0 { -44.0 } else { 44.0 };
                let next = (st.scroll_y + step).clamp(0.0, st.max_scroll_y);
                if (next - st.scroll_y).abs() > 0.5 {
                    st.scroll_y = next;
                    true
                } else {
                    false
                }
            });
            if changed {
                unsafe {
                    sync_child_edits(hwnd);
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            let scale = dpi_scale(hwnd);
            let x = ((lparam & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam >> 16) & 0xFFFF) as i16 as f32) / scale;
            let changed = SSTATE.with(|s| {
                let mut st = s.borrow_mut();
                let mut found = HitAction::None;
                // Search in reverse so floating popover hitboxes win over underlying cards!
                for hb in st.hitboxes.iter().rev() {
                    if pt_in(&hb.rc, x, y) {
                        found = hb.action.clone();
                        break;
                    }
                }
                if st.hover != found {
                    st.hover = found;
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
            let x = ((lparam & 0xFFFF) as i16 as f32) / scale;
            let y = (((lparam >> 16) & 0xFFFF) as i16 as f32) / scale;

            let (action, main_hwnd, was_popover_open, clicked_inside_popover, ui_lang) = SSTATE.with(|s| {
                let st = s.borrow();
                let inside = st.popover_rect.is_some_and(|r| pt_in(&r, x, y));
                let mut found = HitAction::None;
                for hb in st.hitboxes.iter().rev() {
                    if pt_in(&hb.rc, x, y) {
                        found = hb.action.clone();
                        break;
                    }
                }
                (
                    found,
                    st.main_hwnd,
                    st.palette_open || st.bg_palette_open,
                    inside,
                    st.config.ui_language,
                )
            });

            if was_popover_open
                && !clicked_inside_popover
                && action != HitAction::TogglePalettePopover
                && action != HitAction::ToggleBgPalettePopover
            {
                SSTATE.with(|s| {
                    let mut st = s.borrow_mut();
                    st.palette_open = false;
                    st.bg_palette_open = false;
                });
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                return 0;
            }

            if action != HitAction::EditKeywords && action != HitAction::EditSearch {
                let was_editing = SSTATE.with(|s| {
                    let mut st = s.borrow_mut();
                    let w = st.editing_keywords || st.editing_search;
                    st.editing_keywords = false;
                    st.editing_search = false;
                    w
                });
                if was_editing {
                    unsafe {
                        sync_child_edits(hwnd);
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                }
            }

            if action != HitAction::None {
                let tr = i18n::tr(ui_lang);
                let mut notify_msg: Option<u32> = None;
                let mut tab_changed = false;
                let mut theme_changed = None;
                let mut toast: Option<&'static str> = None;

                SSTATE.with(|s| {
                    let mut st = s.borrow_mut();
                    match action {
                        HitAction::Tab(t) | HitAction::GoToTab(t) => {
                            st.tab = t;
                            st.scroll_y = 0.0;
                            st.recording_hotkey = false;
                            st.recording_secondary = false;
                            st.recording_target_idx = None;
                            st.editing_keywords = false;
                            st.editing_search = false;
                            st.palette_open = false;
                            st.bg_palette_open = false;
                            st.picking_window = false;
                            tab_changed = true;
                        }
                        HitAction::UiLang(ul) => {
                            st.config.ui_language = ul;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::Theme(tm) => {
                            st.config.theme = tm;
                            theme_changed = Some((tm, st.config.accent));
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::Accent(ac) => {
                            st.config.accent = ac;
                            st.palette_open = false;
                            theme_changed = Some((st.config.theme, ac));
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::TogglePalettePopover => {
                            st.palette_open = !st.palette_open;
                            st.bg_palette_open = false;
                        }
                        HitAction::ToggleBgPalettePopover => {
                            st.bg_palette_open = !st.bg_palette_open;
                            st.palette_open = false;
                        }
                        HitAction::PickPopoverColor(r, g, b) => {
                            let ac = AccentColor::Custom { r, g, b };
                            st.config.accent = ac;
                            st.palette_open = false;
                            theme_changed = Some((st.config.theme, ac));
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::PickBgPopoverColor(r, g, b) => {
                            st.config.overlay_look.bg = OverlayBgMode::Custom { r, g, b };
                            st.bg_palette_open = false;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::OverlayBg(m) => {
                            st.config.overlay_look.bg = m;
                            st.bg_palette_open = false;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::OverlayOpacity(op) => {
                            st.config.overlay_look.opacity = op;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::OverlayBorder(b) => {
                            st.config.overlay_look.border = b;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::OverlayFontSize(fs) => {
                            st.config.overlay_look.font_size = fs;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::OverlayCorners(c) => {
                            st.config.overlay_look.corners = c;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::OverlayIndicator(ind) => {
                            st.config.overlay_look.indicator = ind;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::Mode(m) => {
                            st.config.mode = m;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::Lang(l) => {
                            st.config.language = l;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::Punct(p) => {
                            st.config.punctuation = p;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::Paste(p) => {
                            st.config.paste_method = p;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::RecordHotkey => {
                            st.recording_hotkey = true;
                            st.recording_secondary = false;
                            st.recording_target_idx = None;
                            notify_msg = Some(WM_SETTINGS_RECORD_HOTKEY);
                        }
                        HitAction::RecordSecondaryHotkey => {
                            st.recording_hotkey = true;
                            st.recording_secondary = true;
                            st.recording_target_idx = None;
                            notify_msg = Some(WM_SETTINGS_RECORD_HOTKEY);
                        }
                        HitAction::ClearSecondaryHotkey => {
                            st.config.secondary_hotkey = None;
                            st.recording_hotkey = false;
                            st.recording_secondary = false;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::ToggleAutoCap => {
                            st.config.auto_capitalize = !st.config.auto_capitalize;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::ToggleConfirm => {
                            st.config.confirm_before_paste = !st.config.confirm_before_paste;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::ToggleCopyBtn => {
                            st.config.show_copy_btn = !st.config.show_copy_btn;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::ToggleCtrlC => {
                            st.config.ctrl_c_copies = !st.config.ctrl_c_copies;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::ToggleAutostart => {
                            let next = !st.autostart_enabled;
                            if crate::system::set_autostart(next) {
                                st.autostart_enabled = next;
                                toast = Some(if ui_lang == UiLanguage::Ru {
                                    if next { "Автозапуск включён" } else { "Автозапуск выключен" }
                                } else {
                                    if next { "Autostart enabled" } else { "Autostart disabled" }
                                });
                            }
                        }
                        HitAction::ToggleAutoUpdates => {
                            st.config.auto_update = !st.config.auto_update;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::TriggerUpdate => {
                            if !st.updating && st.available_update.is_some() {
                                st.updating = true;
                                st.update_anim_tick = 0;
                                notify_msg = Some(WM_SETTINGS_START_UPDATE);
                            }
                        }
                        HitAction::ToggleSaveHistory => {
                            st.config.save_history = !st.config.save_history;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::HistoryLimit(lim) => {
                            st.config.history_limit = lim;
                            st.history.apply_limit(lim);
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::EditSearch => {
                            st.editing_search = true;
                            tab_changed = true;
                        }
                        HitAction::ToggleVoiceSend => {
                            st.config.voice_send_enabled = !st.config.voice_send_enabled;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::ToggleVoiceSendEnter => {
                            st.config.voice_send_enter = !st.config.voice_send_enter;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::EditKeywords => {
                            st.editing_keywords = true;
                            tab_changed = true;
                        }
                        HitAction::OpenWindowPicker => {
                            st.picking_window = !st.picking_window;
                            if st.picking_window {
                                st.open_windows = list_open_windows();
                            }
                        }
                        HitAction::PickRunningWindow(idx) => {
                            if let Some(win) = st.open_windows.get(idx).cloned() {
                                if !st
                                    .config
                                    .app_targets
                                    .iter()
                                    .any(|t| t.process_name.eq_ignore_ascii_case(&win.process_name))
                                {
                                    let short_name = win
                                        .process_name
                                        .strip_suffix(".exe")
                                        .or_else(|| win.process_name.strip_suffix(".EXE"))
                                        .unwrap_or(&win.process_name)
                                        .to_string();
                                    let default_vk = 0x31u16 + (st.config.app_targets.len() as u16 % 9);
                                    st.config.app_targets.push(AppTargetBinding {
                                        display_name: short_name,
                                        process_name: win.process_name,
                                        hotkey: CustomHotkey {
                                            ctrl: false,
                                            alt: true,
                                            shift: false,
                                            vk: default_vk,
                                        },
                                        press_enter: true,
                                        return_focus: true,
                                    });
                                    notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                                    toast = Some(tr.toast_window_added);
                                }
                            }
                            st.picking_window = false;
                        }
                        HitAction::RecordTargetHotkey(idx) => {
                            st.recording_hotkey = true;
                            st.recording_secondary = false;
                            st.recording_target_idx = Some(idx);
                            notify_msg = Some(WM_SETTINGS_RECORD_HOTKEY);
                        }
                        HitAction::ToggleTargetEnter(idx) => {
                            if let Some(t) = st.config.app_targets.get_mut(idx) {
                                t.press_enter = !t.press_enter;
                                notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                            }
                        }
                        HitAction::ToggleTargetReturn(idx) => {
                            if let Some(t) = st.config.app_targets.get_mut(idx) {
                                t.return_focus = !t.return_focus;
                                notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                            }
                        }
                        HitAction::RemoveTarget(idx) => {
                            if idx < st.config.app_targets.len() {
                                st.config.app_targets.remove(idx);
                                notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                            }
                        }
                        HitAction::Anchor(a) => {
                            st.config.overlay_geom.anchor = a;
                            st.config.overlay_geom.offset_x = 0;
                            st.config.overlay_geom.bottom_margin = match a {
                                OverlayAnchor::TopCenter => 24,
                                OverlayAnchor::Center => 0,
                                _ => 68,
                            };
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::Style(style) => {
                            st.config.overlay_geom.style = style;
                            st.config.overlay_geom.height = None;
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                        }
                        HitAction::ResetPanel => {
                            st.config.overlay_geom = OverlayGeometry::default();
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                            toast = Some(tr.toast_reset);
                        }
                        HitAction::ResetAllDefaults => {
                            let keep_ui_lang = st.config.ui_language;
                            let mut def = AppConfig::default();
                            def.ui_language = keep_ui_lang;
                            st.config = def;
                            st.palette_open = false;
                            st.bg_palette_open = false;
                            theme_changed = Some((st.config.theme, st.config.accent));
                            notify_msg = Some(WM_SETTINGS_CONFIG_CHANGED);
                            toast = Some(if keep_ui_lang == UiLanguage::Ru {
                                "Настройки сброшены по умолчанию"
                            } else {
                                "Settings reset to defaults"
                            });
                        }
                        HitAction::ClearHistory => {
                            st.history.clear();
                            st.expanded_hist_id = None;
                            st.scroll_y = 0.0;
                            notify_msg = Some(WM_SETTINGS_HISTORY_CLEAR);
                            toast = Some(tr.toast_history_cleared);
                        }
                        HitAction::ToggleExpandHistory(idx) => {
                            let id = st.history.filtered(&st.search_query).get(idx).map(|e| e.id);
                            if let Some(eid) = id {
                                if st.expanded_hist_id == Some(eid) {
                                    st.expanded_hist_id = None;
                                } else {
                                    st.expanded_hist_id = Some(eid);
                                }
                            }
                        }
                        HitAction::PinHistory(idx) => {
                            let id = st.history.filtered(&st.search_query).get(idx).map(|e| e.id);
                            if let Some(eid) = id {
                                let now_pinned = st.history.toggle_pin(eid);
                                notify_msg = Some(WM_SETTINGS_HISTORY_CLEAR);
                                toast = Some(if ui_lang == UiLanguage::Ru {
                                    if now_pinned { "Закреплено" } else { "Откреплено" }
                                } else {
                                    if now_pinned { "Pinned" } else { "Unpinned" }
                                });
                            }
                        }
                        HitAction::CopyHistory(idx) => {
                            let hit = st
                                .history
                                .filtered(&st.search_query)
                                .get(idx)
                                .map(|e| (e.id, e.text.clone()));
                            if let Some((eid, text)) = hit {
                                st.pending_history_text = text;
                                st.copied_hist_id = Some(eid);
                                notify_msg = Some(WM_SETTINGS_HISTORY_COPY);
                                toast = Some(tr.toast_copied);
                            }
                        }
                        HitAction::DeleteHistory(idx) => {
                            let id = st.history.filtered(&st.search_query).get(idx).map(|e| e.id);
                            if let Some(eid) = id {
                                if st.expanded_hist_id == Some(eid) {
                                    st.expanded_hist_id = None;
                                }
                                st.history.delete(eid);
                                notify_msg = Some(WM_SETTINGS_HISTORY_CLEAR);
                            }
                        }
                        HitAction::VersionBadge => {
                            crate::system::open_url("https://github.com/GEZEDOR/zor");
                        }
                        HitAction::None => {}
                    }
                });

                if let Some((tm, ac)) = theme_changed {
                    let pal = ThemePalette::resolve(tm, ac);
                    SSTATE.with(|s| s.borrow_mut().palette = pal);
                    apply_titlebar_theme(hwnd, pal.is_dark);
                    refresh_search_brush(tm, ac);
                }
                if tab_changed {
                    unsafe {
                        sync_child_edits(hwnd);
                    }
                }
                if let Some(m) = notify_msg {
                    if m == WM_SETTINGS_START_UPDATE {
                        unsafe {
                            SetTimer(hwnd, UPDATE_ANIM_TIMER_ID, 380, None);
                        }
                    }
                    if main_hwnd != 0 {
                        unsafe {
                            PostMessageW(main_hwnd as HWND, m, 0, 0);
                        }
                    }
                }
                if let Some(tmsg) = toast {
                    show_toast(hwnd, tmsg);
                } else {
                    unsafe {
                        InvalidateRect(hwnd, ptr::null(), 0);
                        UpdateWindow(hwnd);
                    }
                }
            }
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
            let (brush, tm, ac) = SSTATE.with(|s| {
                let st = s.borrow();
                (st.search_bg_brush, st.config.theme, st.config.accent)
            });
            let pal = ThemePalette::resolve(tm, ac);
            unsafe {
                SetTextColor(hdc, rgb(pal.text_rgb.0, pal.text_rgb.1, pal.text_rgb.2));
                SetBkColor(
                    hdc,
                    rgb(pal.input_bg_rgb.0, pal.input_bg_rgb.1, pal.input_bg_rgb.2),
                );
            }
            brush as LRESULT
        }
        WM_PAINT => {
            unsafe { paint_settings_d2d(hwnd) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn draw_pill_choice(
    rt: &ID2D1HwndRenderTarget,
    rc: D2D_RECT_F,
    label: &str,
    fmt: &IDWriteTextFormat,
    active: bool,
    hovered: bool,
    pal: &ThemePalette,
) {
    fill_round_rect(
        rt,
        rc,
        7.0,
        if active {
            pal.accent
        } else if hovered {
            pal.surface_hover
        } else {
            pal.bg
        },
    );
    stroke_round_rect(
        rt,
        rc,
        7.0,
        1.0,
        if active { pal.accent } else { pal.border },
    );
    draw_text(
        rt,
        label,
        fmt,
        rc,
        if active {
            rgba(255, 255, 255, 1.0)
        } else {
            pal.text_secondary
        },
    );
}

unsafe fn draw_setting_card_shell(
    rt: &ID2D1HwndRenderTarget,
    rc: D2D_RECT_F,
    title: &str,
    desc: &str,
    right_reserve: f32,
    hovered: bool,
    fmt_title: &IDWriteTextFormat,
    fmt_desc: &IDWriteTextFormat,
    pal: &ThemePalette,
) {
    fill_round_rect(
        rt,
        rc,
        10.0,
        if hovered { pal.surface_hover } else { pal.surface },
    );
    stroke_round_rect(
        rt,
        rc,
        10.0,
        1.0,
        if hovered { pal.accent } else { pal.border },
    );
    let text_right = (rc.right - right_reserve).max(rc.left + 120.0);
    let compact = (rc.bottom - rc.top) <= 50.0;
    let t_top = if compact { rc.top + 5.0 } else { rc.top + 8.0 };
    let d_top = if compact { rc.top + 23.0 } else { rc.top + 28.0 };
    draw_text(
        rt,
        title,
        fmt_title,
        rect_f(rc.left + 14.0, t_top, text_right, t_top + 19.0),
        pal.text,
    );
    draw_text(
        rt,
        desc,
        fmt_desc,
        rect_f(rc.left + 14.0, d_top, text_right, d_top + 18.0),
        pal.text_muted,
    );
}

unsafe fn paint_settings_d2d(hwnd: HWND) {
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

    SSTATE.with(|s| {
        let mut st = s.borrow_mut();
        let tab = st.tab;
        let cfg = st.config.clone();
        let hover = st.hover.clone();
        let rec_hk = st.recording_hotkey;
        let rec_secondary = st.recording_secondary;
        let rec_target_idx = st.recording_target_idx;
        let editing_kw = st.editing_keywords;
        let editing_srch = st.editing_search;
        let palette_open = st.palette_open;
        let bg_palette_open = st.bg_palette_open;
        let picking_window = st.picking_window;
        let open_windows = st.open_windows.clone();
        let scroll_y = st.scroll_y;
        let expanded_id = st.expanded_hist_id;
        let copied_id = st.copied_hist_id;
        let autostart_on = st.autostart_enabled;
        let avail_update = st.available_update.clone();
        let is_updating = st.updating;
        let update_anim_tick = st.update_anim_tick;
        let toast_text = st.toast_text.clone();
        let query = st.search_query.clone();
        let history_entries: Vec<(u64, String, String, String, bool)> = st
            .history
            .filtered(&query)
            .into_iter()
            .map(|e| (e.id, e.time_label.clone(), e.lang.clone(), e.text.clone(), e.pinned))
            .collect();
        let total_hist = st.history.entries.len();
        let pal = st.palette;
        let tr = i18n::tr(cfg.ui_language);

        let mut hitboxes: Vec<HitBox> = Vec::with_capacity(48);
        let mut popover_rect: Option<D2D_RECT_F> = None;
        let content_end_y: f32;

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
            rt.Clear(Some(&pal.bg));

            let stroke = &gfx.d2d.round_stroke;

            let sb_bg = if pal.is_dark {
                rgba(13, 13, 17, 1.0)
            } else {
                rgba(238, 238, 245, 1.0)
            };
            if let Some(b) = brush(rt, sb_bg) {
                rt.FillRectangle(&rect_f(0.0, 0.0, SIDEBAR_W, h), &b);
            }
            if let Some(b) = brush(rt, pal.divider) {
                rt.DrawLine(pt_f(SIDEBAR_W, 0.0), pt_f(SIDEBAR_W, h), &b, 1.0, None);
            }

            let badge_rc = rect_f(18.0, 18.0, 42.0, 42.0);
            fill_round_rect(rt, badge_rc, 7.0, pal.accent);
            draw_icon_mic(
                rt,
                &gfx.d2d.factory,
                stroke,
                (badge_rc.left + badge_rc.right) * 0.5,
                (badge_rc.top + badge_rc.bottom) * 0.5,
                7.6,
                rgba(255, 255, 255, 1.0),
            );
            draw_text(rt, "ZOR", &gfx.fmt_brand, rect_f(52.0, 17.0, 118.0, 43.0), pal.text);
            let ver_rc = rect_f(118.0, 20.0, 170.0, 41.0);
            draw_text(
                rt,
                concat!("v", env!("CARGO_PKG_VERSION")),
                &gfx.fmt_small,
                ver_rc,
                if hover == HitAction::VersionBadge { pal.accent } else { pal.text_muted },
            );
            hitboxes.push(HitBox { rc: ver_rc, action: HitAction::VersionBadge });

            let nav_items = [
                (
                    SettingsTab::Overview,
                    if cfg.ui_language == UiLanguage::Ru { "Обзор".to_string() } else { "Overview".to_string() },
                ),
                (SettingsTab::General, tr.tab_general.to_string()),
                (SettingsTab::Panel, tr.tab_panel.to_string()),
                (
                    SettingsTab::Personalization,
                    if cfg.ui_language == UiLanguage::Ru { "Персонализация".to_string() } else { "Personalization".to_string() },
                ),
                (SettingsTab::Commands, tr.tab_apps.to_string()),
                (
                    SettingsTab::History,
                    if total_hist > 0 {
                        format!("{} ({total_hist})", tr.tab_history)
                    } else {
                        tr.tab_history.to_string()
                    },
                ),
            ];
            let mut ny = 64.0;
            for (t, label) in nav_items {
                let nrc = rect_f(12.0, ny, SIDEBAR_W - 12.0, ny + 36.0);
                let act = tab == t;
                let hov = hover == HitAction::Tab(t);
                if act {
                    fill_round_rect(rt, nrc, 8.0, pal.accent_soft);
                    fill_round_rect(rt, rect_f(14.0, ny + 8.0, 17.0, ny + 28.0), 1.5, pal.accent);
                } else if hov {
                    fill_round_rect(rt, nrc, 8.0, pal.surface_hover);
                }
                let ic_col = if act { pal.accent } else { pal.text_muted };
                let icx = 32.0;
                let icy = ny + 18.0;
                match t {
                    SettingsTab::Overview => draw_icon_home(rt, stroke, icx, icy, 6.2, ic_col),
                    SettingsTab::General => draw_icon_settings(rt, stroke, icx, icy, 6.2, ic_col),
                    SettingsTab::Panel => draw_icon_mic(rt, &gfx.d2d.factory, stroke, icx, icy, 6.2, ic_col),
                    SettingsTab::Personalization => draw_icon_palette(rt, icx, icy, 7.5, &pal, act, hov),
                    SettingsTab::Commands => draw_icon_check(rt, stroke, icx, icy, 6.0, ic_col),
                    SettingsTab::History => draw_icon_history(rt, stroke, icx, icy, 6.4, ic_col),
                }
                draw_text(
                    rt,
                    &label,
                    &gfx.fmt_nav,
                    rect_f(48.0, ny, SIDEBAR_W - 16.0, ny + 36.0),
                    if act { pal.text } else { pal.text_secondary },
                );
                hitboxes.push(HitBox {
                    rc: nrc,
                    action: HitAction::Tab(t),
                });
                ny += 42.0;
            }

            // Bottom-left sidebar Update button (appears automatically when a newer GitHub Release exists!)
            if let Some(ref upd_ver) = avail_update {
                let upd_rc = rect_f(12.0, h - 50.0, SIDEBAR_W - 12.0, h - 14.0);
                let upd_hov = hover == HitAction::TriggerUpdate;
                fill_round_rect(
                    rt,
                    upd_rc,
                    8.0,
                    if is_updating {
                        pal.surface_hover
                    } else if upd_hov {
                        pal.accent
                    } else {
                        pal.accent_soft
                    },
                );
                stroke_round_rect(rt, upd_rc, 8.0, 1.0, pal.accent);
                let upd_col = if upd_hov && !is_updating {
                    rgba(255, 255, 255, 1.0)
                } else {
                    pal.accent
                };
                if is_updating {
                    let base = if cfg.ui_language == UiLanguage::Ru {
                        "Обновление"
                    } else {
                        "Updating"
                    };
                    let dots = match update_anim_tick % 3 {
                        0 => ".",
                        1 => "..",
                        _ => "...",
                    };
                    let (bw, _) = gfx.d2d.measure_text(base, &gfx.fmt_small, 140.0, 24.0);
                    let (dw, _) = gfx.d2d.measure_text("...", &gfx.fmt_small, 30.0, 24.0);
                    let start_x = ((upd_rc.left + upd_rc.right - (bw + dw)) * 0.5).max(upd_rc.left + 8.0);
                    let anim_lbl = format!("{base}{dots}");
                    draw_text(
                        rt,
                        &anim_lbl,
                        &gfx.fmt_small,
                        rect_f(start_x, upd_rc.top, upd_rc.right - 4.0, upd_rc.bottom),
                        upd_col,
                    );
                } else {
                    let upd_lbl = if cfg.ui_language == UiLanguage::Ru {
                        format!("Обновить {upd_ver}")
                    } else {
                        format!("Update {upd_ver}")
                    };
                    draw_text(rt, &upd_lbl, &gfx.fmt_small_center, upd_rc, upd_col);
                }
                hitboxes.push(HitBox { rc: upd_rc, action: HitAction::TriggerUpdate });
            }

            let cx0 = SIDEBAR_W + 24.0;
            let cx1 = w - 24.0;
            let cw = cx1 - cx0;

            let (page_title, page_sub) = match tab {
                SettingsTab::Overview => (
                    if cfg.ui_language == UiLanguage::Ru { "Обзор" } else { "Overview" },
                    if cfg.ui_language == UiLanguage::Ru {
                        "Быстрая настройка и все активные горячие клавиши ZOR"
                    } else {
                        "Quick setup and all active ZOR hotkeys"
                    },
                ),
                SettingsTab::General => (tr.tab_general, tr.page_general_sub),
                SettingsTab::Panel => (tr.tab_panel, tr.page_panel_sub),
                SettingsTab::Personalization => (
                    if cfg.ui_language == UiLanguage::Ru { "Персонализация" } else { "Personalization" },
                    if cfg.ui_language == UiLanguage::Ru {
                        "Тема, цвета, фон, прозрачность, шрифт и индикатор панели"
                    } else {
                        "Theme, colors, overlay background, opacity, font, and indicator"
                    },
                ),
                SettingsTab::Commands => (tr.tab_apps, tr.page_apps_sub),
                SettingsTab::History => (tr.tab_history, tr.page_history_sub),
            };

            let clip_rect = rect_f(SIDEBAR_W + 1.0, 0.0, w, h);
            rt.PushAxisAlignedClip(&clip_rect, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

            let mut y = if tab == SettingsTab::History {
                18.0
            } else {
                18.0 - scroll_y
            };
            draw_text(rt, page_title, &gfx.fmt_title, rect_f(cx0, y, cx1 - 130.0, y + 28.0), pal.text);
            if tab == SettingsTab::General {
                let rst_lbl = if cfg.ui_language == UiLanguage::Ru {
                    "Сбросить всё"
                } else {
                    "Reset defaults"
                };
                let rst_w = if cfg.ui_language == UiLanguage::Ru {
                    114.0
                } else {
                    122.0
                };
                let rst_rc = rect_f(cx1 - rst_w, y + 10.0, cx1, y + 38.0);
                let rst_hov = hover == HitAction::ResetAllDefaults;
                fill_round_rect(
                    rt,
                    rst_rc,
                    8.0,
                    if rst_hov { rgba(220, 38, 38, 0.22) } else { pal.surface },
                );
                stroke_round_rect(
                    rt,
                    rst_rc,
                    8.0,
                    1.0,
                    if rst_hov { rgba(239, 68, 68, 0.75) } else { pal.border },
                );
                draw_text(
                    rt,
                    rst_lbl,
                    &gfx.fmt_small_center,
                    rst_rc,
                    if rst_hov { rgba(239, 68, 68, 1.0) } else { pal.text_secondary },
                );
                hitboxes.push(HitBox {
                    rc: rst_rc,
                    action: HitAction::ResetAllDefaults,
                });
            }
            y += 28.0;
            draw_text(rt, page_sub, &gfx.fmt_card_desc, rect_f(cx0, y, cx1, y + 18.0), pal.text_muted);
            y += 30.0;

            match tab {
                SettingsTab::Overview => {
                    let gap = 12.0;

                    // Quick Setup card (Mode + Speech Language + Punctuation in one glance)
                    let qs_h = 112.0;
                    let qs_rc = rect_f(cx0, y, cx1, y + qs_h);
                    fill_round_rect(rt, qs_rc, 12.0, pal.surface);
                    stroke_round_rect(rt, qs_rc, 12.0, 1.0, pal.border);

                    let qs_hdr = if cfg.ui_language == UiLanguage::Ru {
                        "Быстрая настройка"
                    } else {
                        "Quick setup"
                    };
                    draw_text(rt, qs_hdr, &gfx.fmt_card_title, rect_f(cx0 + 16.0, y + 10.0, cx1 - 16.0, y + 28.0), pal.text);

                    // Row 1: Mode (left) & Language (right)
                    let r1_y = y + 36.0;
                    for (i, (m, lbl)) in [(ActivationMode::Toggle, tr.mode_toggle), (ActivationMode::PushToTalk, tr.mode_ptt)].iter().enumerate() {
                        let brc = rect_f(cx0 + 16.0 + (i as f32) * 90.0, r1_y, cx0 + 100.0 + (i as f32) * 90.0, r1_y + 28.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, cfg.mode == *m, hover == HitAction::Mode(*m), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Mode(*m) });
                    }
                    for (i, (l, lbl)) in [(LanguageMode::Auto, tr.asr_auto), (LanguageMode::Ru, tr.asr_ru), (LanguageMode::En, tr.asr_en)].iter().enumerate() {
                        let brc = rect_f(cx1 - 186.0 + (i as f32) * 58.0, r1_y, cx1 - 134.0 + (i as f32) * 58.0, r1_y + 28.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, cfg.language == *l, hover == HitAction::Lang(*l), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Lang(*l) });
                    }

                    // Row 2: Punctuation (left) & Paste method (right)
                    let r2_y = y + 72.0;
                    for (i, (p, lbl)) in [(PunctuationMode::Auto, tr.punct_auto), (PunctuationMode::VoiceCommands, tr.punct_voice), (PunctuationMode::Off, tr.punct_off)].iter().enumerate() {
                        let brc = rect_f(cx0 + 16.0 + (i as f32) * 68.0, r2_y, cx0 + 78.0 + (i as f32) * 68.0, r2_y + 28.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, cfg.punctuation == *p, hover == HitAction::Punct(*p), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Punct(*p) });
                    }
                    for (i, (pm, lbl)) in [(PasteMethod::DirectType, tr.paste_direct), (PasteMethod::Clipboard, tr.paste_clipboard)].iter().enumerate() {
                        let brc = rect_f(cx1 - 186.0 + (i as f32) * 90.0, r2_y, cx1 - 102.0 + (i as f32) * 90.0, r2_y + 28.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, cfg.paste_method == *pm, hover == HitAction::Paste(*pm), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Paste(*pm) });
                    }
                    y += qs_h + gap;

                    // ShareX-style Hotkeys & Shortcuts Card
                    let mut rows: Vec<(String, String, bool, Option<HitAction>)> = Vec::new();
                    let main_hk_lbl = if rec_hk && !rec_secondary && rec_target_idx.is_none() {
                        tr.hotkey_press.to_string()
                    } else {
                        cfg.custom_hotkey.label()
                    };
                    rows.push((
                        main_hk_lbl,
                        if cfg.ui_language == UiLanguage::Ru { "Запуск / остановка диктовки".into() } else { "Start / Stop voice dictation".into() },
                        true,
                        Some(HitAction::RecordHotkey),
                    ));
                    rows.push((
                        "Esc".into(),
                        if cfg.ui_language == UiLanguage::Ru { "Отменить запись и закрыть панель".into() } else { "Cancel dictation and hide overlay".into() },
                        true,
                        None,
                    ));
                    rows.push((
                        "Ctrl + C".into(),
                        if cfg.ui_language == UiLanguage::Ru { "Скопировать текст с панели".into() } else { "Copy overlay text to clipboard".into() },
                        cfg.ctrl_c_copies,
                        Some(HitAction::ToggleCtrlC),
                    ));
                    rows.push((
                        "Ctrl + Enter".into(),
                        if cfg.ui_language == UiLanguage::Ru { "Вставить текст во время правки".into() } else { "Insert text while editing".into() },
                        true,
                        None,
                    ));
                    rows.push((
                        if cfg.ui_language == UiLanguage::Ru { "Клик по тексту".into() } else { "Click overlay text".into() },
                        if cfg.ui_language == UiLanguage::Ru { "Пауза и редактирование (Ctrl+A / Ctrl+Bksp)".into() } else { "Pause and edit inline (Ctrl+A / Ctrl+Bksp)".into() },
                        true,
                        None,
                    ));
                    rows.push((
                        if cfg.ui_language == UiLanguage::Ru { "ПКМ по панели".into() } else { "Right-click overlay".into() },
                        if cfg.ui_language == UiLanguage::Ru { "Открыть настройки внешнего вида".into() } else { "Open overlay appearance settings".into() },
                        true,
                        Some(HitAction::GoToTab(SettingsTab::Panel)),
                    ));
                    if cfg.voice_send_enabled && !cfg.voice_send_words.trim().is_empty() {
                        let pretty_kw: String = cfg
                            .voice_send_words
                            .split([',', ';', '|'])
                            .map(|w| w.trim())
                            .filter(|w| !w.is_empty())
                            .map(|w| {
                                let mut ch = w.chars();
                                match ch.next() {
                                    Some(first) => first.to_uppercase().collect::<String>() + ch.as_str(),
                                    None => String::new(),
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" | ");
                        rows.push((
                            pretty_kw,
                            if cfg.ui_language == UiLanguage::Ru { "Голосовая отправка по кодовому слову".into() } else { "Voice send trigger keyword".into() },
                            true,
                            Some(HitAction::GoToTab(SettingsTab::Commands)),
                        ));
                    }
                    for (idx, t) in cfg.app_targets.iter().enumerate() {
                        let hk_s = if rec_hk && rec_target_idx == Some(idx) {
                            "...".to_string()
                        } else {
                            t.hotkey.label()
                        };
                        rows.push((
                            hk_s,
                            if cfg.ui_language == UiLanguage::Ru {
                                format!("Отправить напрямую в {}", t.display_name)
                            } else {
                                format!("Send directly to {}", t.display_name)
                            },
                            true,
                            Some(HitAction::RecordTargetHotkey(idx)),
                        ));
                    }

                    let row_h = 38.0f32;
                    let card_h = 56.0 + (rows.len() as f32) * row_h + 10.0;
                    let hk_card = rect_f(cx0, y, cx1, y + card_h);
                    fill_round_rect(rt, hk_card, 12.0, pal.surface);
                    stroke_round_rect(rt, hk_card, 12.0, 1.0, pal.border);

                    let hk_title = if cfg.ui_language == UiLanguage::Ru {
                        "Горячие клавиши ZOR"
                    } else {
                        "ZOR hotkeys"
                    };
                    let hk_sub = if cfg.ui_language == UiLanguage::Ru {
                        "Нажмите на бинд, чтобы сразу переназначить или переключить"
                    } else {
                        "Click any highlighted bind to change or toggle it right here"
                    };
                    draw_text(rt, hk_title, &gfx.fmt_card_title, rect_f(cx0 + 16.0, y + 12.0, cx1 - 16.0, y + 30.0), pal.text);
                    draw_text(rt, hk_sub, &gfx.fmt_card_desc, rect_f(cx0 + 16.0, y + 31.0, cx1 - 16.0, y + 48.0), pal.text_muted);

                    let mut ry = y + 56.0;
                    for (i, (key_lbl, desc, active, click_act)) in rows.into_iter().enumerate() {
                        if let Some(db) = brush(rt, pal.divider) {
                            rt.DrawLine(pt_f(cx0 + 16.0, ry), pt_f(cx1 - 16.0, ry), &db, 1.0, None);
                        }
                        let row_rc = rect_f(cx0 + 8.0, ry + 2.0, cx1 - 8.0, ry + row_h - 2.0);
                        let is_hov = click_act.as_ref().is_some_and(|a| hover == *a);
                        if is_hov {
                            fill_round_rect(rt, row_rc, 7.0, pal.surface_hover);
                        }

                        // Accent checkmark circle (ShareX style)
                        let ccx = cx0 + 26.0;
                        let ccy = ry + row_h * 0.5;
                        let ccol = if active { pal.accent } else { pal.text_muted };
                        if let Some(cb) = brush(rt, ccol) {
                            rt.DrawEllipse(
                                &D2D1_ELLIPSE { point: pt_f(ccx, ccy), radiusX: 7.5, radiusY: 7.5 },
                                &cb,
                                1.3,
                                None,
                            );
                        }
                        if active {
                            draw_icon_check(rt, stroke, ccx, ccy, 4.2, ccol);
                        }

                        // Keycap pill(s)
                        if i == 0 {
                            let has_sec = cfg.secondary_hotkey.is_some() || (rec_hk && rec_secondary);
                            let is_rec_main = rec_hk && !rec_secondary && rec_target_idx.is_none();
                            let is_rec_sec = rec_hk && rec_secondary;

                            if !has_sec {
                                let k1_rc = rect_f(cx0 + 44.0, ry + 6.0, cx0 + 192.0, ry + row_h - 6.0);
                                let plus_rc = rect_f(cx0 + 198.0, ry + 6.0, cx0 + 224.0, ry + row_h - 6.0);
                                let k1_hov = hover == HitAction::RecordHotkey;
                                let plus_hov = hover == HitAction::RecordSecondaryHotkey;

                                fill_round_rect(rt, k1_rc, 6.0, if is_rec_main { pal.accent } else if k1_hov { pal.accent_soft } else { pal.bg });
                                stroke_round_rect(rt, k1_rc, 6.0, 1.0, if is_rec_main || k1_hov { pal.accent } else { pal.border });
                                draw_text(rt, &key_lbl, &gfx.fmt_small_center, k1_rc, if is_rec_main { rgba(255, 255, 255, 1.0) } else { pal.text });

                                fill_round_rect(rt, plus_rc, 6.0, if plus_hov { pal.accent_soft } else { pal.bg });
                                stroke_round_rect(rt, plus_rc, 6.0, 1.0, if plus_hov { pal.accent } else { pal.border });
                                draw_text(rt, "+", &gfx.fmt_btn, plus_rc, if plus_hov { pal.accent } else { pal.text_muted });

                                hitboxes.push(HitBox { rc: plus_rc, action: HitAction::RecordSecondaryHotkey });
                                hitboxes.push(HitBox { rc: k1_rc, action: HitAction::RecordHotkey });
                            } else {
                                let k1_rc = rect_f(cx0 + 44.0, ry + 6.0, cx0 + 122.0, ry + row_h - 6.0);
                                let k2_rc = rect_f(cx0 + 126.0, ry + 6.0, cx0 + 200.0, ry + row_h - 6.0);
                                let clr_rc = rect_f(cx0 + 204.0, ry + 6.0, cx0 + 224.0, ry + row_h - 6.0);
                                let k1_hov = hover == HitAction::RecordHotkey;
                                let k2_hov = hover == HitAction::RecordSecondaryHotkey;
                                let clr_hov = hover == HitAction::ClearSecondaryHotkey;

                                fill_round_rect(rt, k1_rc, 6.0, if is_rec_main { pal.accent } else if k1_hov { pal.accent_soft } else { pal.bg });
                                stroke_round_rect(rt, k1_rc, 6.0, 1.0, if is_rec_main || k1_hov { pal.accent } else { pal.border });
                                draw_text(rt, &key_lbl, &gfx.fmt_small_center, k1_rc, if is_rec_main { rgba(255, 255, 255, 1.0) } else { pal.text });

                                let sec_lbl = if is_rec_sec {
                                    "...".to_string()
                                } else {
                                    cfg.secondary_hotkey.map(|h| h.label()).unwrap_or_default()
                                };
                                fill_round_rect(rt, k2_rc, 6.0, if is_rec_sec { pal.accent } else if k2_hov { pal.accent_soft } else { pal.bg });
                                stroke_round_rect(rt, k2_rc, 6.0, 1.0, if is_rec_sec || k2_hov { pal.accent } else { pal.border });
                                draw_text(rt, &sec_lbl, &gfx.fmt_small_center, k2_rc, if is_rec_sec { rgba(255, 255, 255, 1.0) } else { pal.text });

                                fill_round_rect(rt, clr_rc, 6.0, if clr_hov { rgba(239, 68, 68, 0.16) } else { pal.bg });
                                stroke_round_rect(rt, clr_rc, 6.0, 1.0, if clr_hov { rgba(239, 68, 68, 0.7) } else { pal.border });
                                draw_icon_close(
                                    rt,
                                    stroke,
                                    (clr_rc.left + clr_rc.right) * 0.5,
                                    (clr_rc.top + clr_rc.bottom) * 0.5,
                                    4.0,
                                    if clr_hov { rgba(239, 68, 68, 1.0) } else { pal.text_muted },
                                );

                                hitboxes.push(HitBox { rc: clr_rc, action: HitAction::ClearSecondaryHotkey });
                                hitboxes.push(HitBox { rc: k2_rc, action: HitAction::RecordSecondaryHotkey });
                                hitboxes.push(HitBox { rc: k1_rc, action: HitAction::RecordHotkey });
                            }

                            draw_text(
                                rt,
                                &desc,
                                &gfx.fmt_small,
                                rect_f(cx0 + 238.0, ry, cx1 - 16.0, ry + row_h),
                                pal.text_secondary,
                            );
                        } else {
                            let key_rc = rect_f(cx0 + 44.0, ry + 6.0, cx0 + 224.0, ry + row_h - 6.0);
                            let is_rec_row = matches!(click_act, Some(HitAction::RecordTargetHotkey(ti)) if rec_hk && rec_target_idx == Some(ti));
                            fill_round_rect(
                                rt,
                                key_rc,
                                6.0,
                                if is_rec_row { pal.accent } else if is_hov { pal.accent_soft } else { pal.bg },
                            );
                            stroke_round_rect(
                                rt,
                                key_rc,
                                6.0,
                                1.0,
                                if is_rec_row || is_hov { pal.accent } else { pal.border },
                            );
                            draw_text(
                                rt,
                                &key_lbl,
                                &gfx.fmt_small_center,
                                key_rc,
                                if is_rec_row { rgba(255, 255, 255, 1.0) } else if active { pal.text } else { pal.text_muted },
                            );

                            draw_text(
                                rt,
                                &desc,
                                &gfx.fmt_small,
                                rect_f(cx0 + 238.0, ry, cx1 - 16.0, ry + row_h),
                                if active { pal.text_secondary } else { pal.text_muted },
                            );

                            if let Some(act) = click_act {
                                hitboxes.push(HitBox { rc: row_rc, action: act });
                            }
                        }
                        ry += row_h;
                    }
                    y += card_h + gap;
                    content_end_y = y + scroll_y + 12.0;
                }
                SettingsTab::General => {
                    let card_h = 54.0;
                    let gap = 8.0;
                    let ru = cfg.ui_language == UiLanguage::Ru;

                    let draw_section = |y_pos: &mut f32, label: &str, top_pad: f32| {
                        *y_pos += top_pad;
                        draw_text(
                            rt,
                            label,
                            &gfx.fmt_small,
                            rect_f(cx0 + 2.0, *y_pos, cx1, *y_pos + 16.0),
                            pal.text_muted,
                        );
                        *y_pos += 20.0;
                    };

                    // 1. APP (most essential: Autostart + UI Language)
                    draw_section(&mut y, if ru { "ПРИЛОЖЕНИЕ" } else { "APP" }, 0.0);

                    let auto_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(
                        rt,
                        auto_rc,
                        if ru { "Автозапуск с Windows" } else { "Start with Windows" },
                        if ru { "Автоматически запускать ZOR в трее при входе в систему" } else { "Launch ZOR automatically in the tray when you sign in" },
                        96.0,
                        hover == HitAction::ToggleAutostart,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    draw_text(rt, if autostart_on { tr.on_label } else { tr.off_label }, &gfx.fmt_small, rect_f(cx1 - 92.0, y + 17.0, cx1 - 54.0, y + 37.0), pal.text_muted);
                    draw_toggle_switch(rt, rect_f(cx1 - 52.0, y + 17.0, cx1 - 14.0, y + 37.0), autostart_on, &pal);
                    hitboxes.push(HitBox { rc: auto_rc, action: HitAction::ToggleAutostart });
                    y += card_h + gap;

                    let upd_cfg_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(
                        rt,
                        upd_cfg_rc,
                        if ru { "Автообновления" } else { "Auto-update" },
                        if ru { "Устанавливать обновления автоматически в режиме простоя" } else { "Automatically install updates when your PC is idle" },
                        96.0,
                        hover == HitAction::ToggleAutoUpdates,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    draw_text(rt, if cfg.auto_update { tr.on_label } else { tr.off_label }, &gfx.fmt_small, rect_f(cx1 - 92.0, y + 17.0, cx1 - 54.0, y + 37.0), pal.text_muted);
                    draw_toggle_switch(rt, rect_f(cx1 - 52.0, y + 17.0, cx1 - 14.0, y + 37.0), cfg.auto_update, &pal);
                    hitboxes.push(HitBox { rc: upd_cfg_rc, action: HitAction::ToggleAutoUpdates });
                    y += card_h + gap;

                    let c1 = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, c1, tr.title_ui_lang, tr.desc_ui_lang, 178.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    for (i, (ul, lbl)) in [(UiLanguage::Ru, "Русский"), (UiLanguage::En, "English")].iter().enumerate() {
                        let brc = rect_f(cx1 - 166.0 + (i as f32) * 80.0, y + 13.0, cx1 - 92.0 + (i as f32) * 80.0, y + 41.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_btn, cfg.ui_language == *ul, hover == HitAction::UiLang(*ul), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::UiLang(*ul) });
                    }
                    y += card_h + gap;

                    // 2. CONTROLS (Hotkey + Mode + Insertion Method)
                    draw_section(&mut y, if ru { "УПРАВЛЕНИЕ" } else { "CONTROLS" }, 8.0);

                    let c6 = rect_f(cx0, y, cx1, y + card_h);
                    let has_sec = cfg.secondary_hotkey.is_some() || (rec_hk && rec_secondary);
                    draw_setting_card_shell(
                        rt,
                        c6,
                        tr.title_hotkey,
                        tr.desc_hotkey,
                        if has_sec { 256.0 } else { 206.0 },
                        false,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    let is_rec_main = rec_hk && !rec_secondary && rec_target_idx.is_none();
                    let hk_lbl = if is_rec_main {
                        tr.hotkey_press.to_string()
                    } else {
                        cfg.custom_hotkey.label()
                    };
                    if !has_sec {
                        let hk_rc = rect_f(cx1 - 196.0, y + 13.0, cx1 - 44.0, y + 41.0);
                        let plus_rc = rect_f(cx1 - 38.0, y + 13.0, cx1 - 12.0, y + 41.0);
                        draw_pill_choice(rt, hk_rc, &hk_lbl, &gfx.fmt_btn, is_rec_main, hover == HitAction::RecordHotkey, &pal);
                        let plus_hov = hover == HitAction::RecordSecondaryHotkey;
                        fill_round_rect(rt, plus_rc, 8.0, if plus_hov { pal.accent_soft } else { pal.bg });
                        stroke_round_rect(rt, plus_rc, 8.0, 1.0, if plus_hov { pal.accent } else { pal.border });
                        draw_text(rt, "+", &gfx.fmt_btn, plus_rc, if plus_hov { pal.accent } else { pal.text_muted });
                        hitboxes.push(HitBox { rc: plus_rc, action: HitAction::RecordSecondaryHotkey });
                        hitboxes.push(HitBox { rc: hk_rc, action: HitAction::RecordHotkey });
                    } else {
                        let hk_rc = rect_f(cx1 - 246.0, y + 13.0, cx1 - 146.0, y + 41.0);
                        let shk_rc = rect_f(cx1 - 140.0, y + 13.0, cx1 - 42.0, y + 41.0);
                        let clr_rc = rect_f(cx1 - 36.0, y + 13.0, cx1 - 12.0, y + 41.0);
                        draw_pill_choice(rt, hk_rc, &hk_lbl, &gfx.fmt_small_center, is_rec_main, hover == HitAction::RecordHotkey, &pal);
                        let shk_lbl = if rec_hk && rec_secondary {
                            "...".to_string()
                        } else {
                            cfg.secondary_hotkey.map(|h| h.label()).unwrap_or_default()
                        };
                        draw_pill_choice(rt, shk_rc, &shk_lbl, &gfx.fmt_small_center, rec_hk && rec_secondary, hover == HitAction::RecordSecondaryHotkey, &pal);
                        let clr_hov = hover == HitAction::ClearSecondaryHotkey;
                        fill_round_rect(rt, clr_rc, 8.0, if clr_hov { rgba(239, 68, 68, 0.16) } else { pal.bg });
                        stroke_round_rect(rt, clr_rc, 8.0, 1.0, if clr_hov { rgba(239, 68, 68, 0.7) } else { pal.border });
                        draw_icon_close(
                            rt,
                            stroke,
                            (clr_rc.left + clr_rc.right) * 0.5,
                            (clr_rc.top + clr_rc.bottom) * 0.5,
                            4.5,
                            if clr_hov { rgba(239, 68, 68, 1.0) } else { pal.text_muted },
                        );
                        hitboxes.push(HitBox { rc: clr_rc, action: HitAction::ClearSecondaryHotkey });
                        hitboxes.push(HitBox { rc: shk_rc, action: HitAction::RecordSecondaryHotkey });
                        hitboxes.push(HitBox { rc: hk_rc, action: HitAction::RecordHotkey });
                    }
                    y += card_h + gap;

                    let c2 = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, c2, tr.title_mode, tr.desc_mode, 198.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    for (i, (m, lbl)) in [(ActivationMode::Toggle, tr.mode_toggle), (ActivationMode::PushToTalk, tr.mode_ptt)].iter().enumerate() {
                        let brc = rect_f(cx1 - 186.0 + (i as f32) * 90.0, y + 13.0, cx1 - 102.0 + (i as f32) * 90.0, y + 41.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_btn, cfg.mode == *m, hover == HitAction::Mode(*m), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Mode(*m) });
                    }
                    y += card_h + gap;

                    let c5 = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, c5, tr.title_paste, tr.desc_paste, 196.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    for (i, (p, lbl)) in [(PasteMethod::DirectType, tr.paste_direct), (PasteMethod::Clipboard, tr.paste_clipboard)].iter().enumerate() {
                        let brc = rect_f(cx1 - 184.0 + (i as f32) * 90.0, y + 13.0, cx1 - 100.0 + (i as f32) * 90.0, y + 41.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, cfg.paste_method == *p, hover == HitAction::Paste(*p), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Paste(*p) });
                    }
                    y += card_h + gap;

                    // 3. SPEECH & TEXT (Speech Language + Punctuation + Capitalization)
                    draw_section(&mut y, if ru { "РАСПОЗНАВАНИЕ И ТЕКСТ" } else { "SPEECH & TEXT" }, 8.0);

                    let c3 = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, c3, tr.title_asr_lang, tr.desc_asr_lang, 190.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    for (i, (l, lbl)) in [(LanguageMode::Auto, tr.asr_auto), (LanguageMode::Ru, tr.asr_ru), (LanguageMode::En, tr.asr_en)].iter().enumerate() {
                        let brc = rect_f(cx1 - 178.0 + (i as f32) * 57.0, y + 13.0, cx1 - 126.0 + (i as f32) * 57.0, y + 41.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_btn, cfg.language == *l, hover == HitAction::Lang(*l), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Lang(*l) });
                    }
                    y += card_h + gap;

                    let c4 = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, c4, tr.title_punct, tr.desc_punct, 214.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    for (i, (p, lbl)) in [(PunctuationMode::Auto, tr.punct_auto), (PunctuationMode::VoiceCommands, tr.punct_voice), (PunctuationMode::Off, tr.punct_off)].iter().enumerate() {
                        let brc = rect_f(cx1 - 202.0 + (i as f32) * 65.0, y + 13.0, cx1 - 142.0 + (i as f32) * 65.0, y + 41.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, cfg.punctuation == *p, hover == HitAction::Punct(*p), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Punct(*p) });
                    }
                    y += card_h + gap;

                    let cap_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, cap_rc, tr.title_autocap, tr.desc_autocap, 96.0, hover == HitAction::ToggleAutoCap, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    draw_text(rt, if cfg.auto_capitalize { tr.on_label } else { tr.off_label }, &gfx.fmt_small, rect_f(cx1 - 92.0, y + 17.0, cx1 - 54.0, y + 37.0), pal.text_muted);
                    draw_toggle_switch(rt, rect_f(cx1 - 52.0, y + 17.0, cx1 - 14.0, y + 37.0), cfg.auto_capitalize, &pal);
                    hitboxes.push(HitBox { rc: cap_rc, action: HitAction::ToggleAutoCap });
                    y += card_h + gap;

                    // 4. OVERLAY BEHAVIOR (less frequent extras)
                    draw_section(&mut y, if ru { "ПОВЕДЕНИЕ ПАНЕЛИ" } else { "OVERLAY BEHAVIOR" }, 8.0);

                    let extra_toggles = [
                        (HitAction::ToggleConfirm, tr.title_confirm, tr.desc_confirm, cfg.confirm_before_paste),
                        (
                            HitAction::ToggleCopyBtn,
                            if ru { "Кнопка копирования на панели" } else { "Copy button on overlay" },
                            if ru { "Показывать иконку быстрого копирования текста на карточке" } else { "Show quick copy icon button on the overlay footer" },
                            cfg.show_copy_btn,
                        ),
                        (
                            HitAction::ToggleCtrlC,
                            if ru { "Копировать по Ctrl+C" } else { "Copy with Ctrl+C" },
                            if ru { "Нажатие Ctrl+C при открытой панели копирует готовый текст" } else { "Pressing Ctrl+C while overlay is open copies recognized text" },
                            cfg.ctrl_c_copies,
                        ),
                    ];
                    for (act, title, desc, on) in extra_toggles {
                        let crc = rect_f(cx0, y, cx1, y + card_h);
                        draw_setting_card_shell(rt, crc, title, desc, 96.0, hover == act, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                        draw_text(rt, if on { tr.on_label } else { tr.off_label }, &gfx.fmt_small, rect_f(cx1 - 92.0, y + 17.0, cx1 - 54.0, y + 37.0), pal.text_muted);
                        draw_toggle_switch(rt, rect_f(cx1 - 52.0, y + 17.0, cx1 - 14.0, y + 37.0), on, &pal);
                        hitboxes.push(HitBox { rc: crc, action: act });
                        y += card_h + gap;
                    }
                    content_end_y = y + scroll_y + 12.0;
                }
                SettingsTab::Panel => {
                    let gap = 12.0;

                    let pos_h = 136.0;
                    let pos_rc = rect_f(cx0, y, cx1, y + pos_h);
                    draw_setting_card_shell(rt, pos_rc, tr.title_position, tr.desc_position, 14.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    let m_w = (cw - 28.0 - 32.0) / 5.0;
                    let m_h = 72.0;
                    let m_y = y + 54.0;
                    let anchor_labels = [
                        (OverlayAnchor::BottomCenter, tr.anchor_bottom),
                        (OverlayAnchor::TopCenter, tr.anchor_top),
                        (OverlayAnchor::BottomLeft, tr.anchor_left),
                        (OverlayAnchor::BottomRight, tr.anchor_right),
                        (OverlayAnchor::Center, tr.anchor_center),
                    ];
                    for (i, (anchor, lbl)) in anchor_labels.iter().enumerate() {
                        let x0 = cx0 + 14.0 + (i as f32) * (m_w + 8.0);
                        let crc = rect_f(x0, m_y, x0 + m_w, m_y + m_h);
                        let act = cfg.overlay_geom.anchor == *anchor;
                        draw_monitor_preview(rt, crc, *anchor, act, hover == HitAction::Anchor(*anchor), &pal);
                        draw_text(rt, lbl, &gfx.fmt_small_center, rect_f(crc.left, crc.bottom - 20.0, crc.right, crc.bottom - 2.0), if act { pal.accent_text } else { pal.text_secondary });
                        hitboxes.push(HitBox { rc: crc, action: HitAction::Anchor(*anchor) });
                    }
                    y += pos_h + gap;

                    let sty_h = 140.0;
                    let sty_rc = rect_f(cx0, y, cx1, y + sty_h);
                    draw_setting_card_shell(rt, sty_rc, tr.title_style, tr.desc_style, 14.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    let s_w = (cw - 28.0 - 12.0) * 0.5;
                    let s_h = 76.0;
                    let s_y = y + 54.0;
                    for (i, (style, lbl)) in [(OverlayStyle::Card, tr.style_card), (OverlayStyle::Compact, tr.style_compact)].iter().enumerate() {
                        let x0 = cx0 + 14.0 + (i as f32) * (s_w + 12.0);
                        let src = rect_f(x0, s_y, x0 + s_w, s_y + s_h);
                        let act = cfg.overlay_geom.style == *style;
                        draw_style_preview(rt, src, *style, act, hover == HitAction::Style(*style), &pal);
                        draw_text(rt, lbl, &gfx.fmt_small_center, rect_f(src.left, src.bottom - 22.0, src.right, src.bottom - 2.0), if act { pal.accent_text } else { pal.text_secondary });
                        hitboxes.push(HitBox { rc: src, action: HitAction::Style(*style) });
                    }
                    y += sty_h + gap;

                    let rst_h = 56.0;
                    let rst_rc = rect_f(cx0, y, cx1, y + rst_h);
                    draw_setting_card_shell(rt, rst_rc, tr.title_reset, tr.desc_reset, 114.0, hover == HitAction::ResetPanel, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    let rst_btn = rect_f(cx1 - 100.0, y + 14.0, cx1 - 14.0, y + 42.0);
                    draw_pill_choice(rt, rst_btn, tr.btn_reset, &gfx.fmt_btn, false, hover == HitAction::ResetPanel, &pal);
                    hitboxes.push(HitBox { rc: rst_btn, action: HitAction::ResetPanel });
                    y += rst_h + gap;
                    content_end_y = y + scroll_y + 12.0;
                }
                SettingsTab::Personalization => {
                    let card_h = 46.0;
                    let gap = 7.0;
                    let ru = cfg.ui_language == UiLanguage::Ru;
                    let look = cfg.overlay_look;

                    // Live Overlay Preview (shows background, opacity, border, corners, font size, indicator in real time!)
                    let pv_h = 84.0;
                    let pv_stage = rect_f(cx0, y, cx1, y + pv_h);
                    fill_round_rect(rt, pv_stage, 12.0, pal.input_bg);
                    stroke_round_rect(rt, pv_stage, 12.0, 1.0, pal.border);

                    // Subtle wallpaper dots behind preview so opacity changes are visibly obvious
                    for gx in 0..11 {
                        for gy in 0..3 {
                            let dx = cx0 + 28.0 + (gx as f32) * 50.0;
                            let dy = y + 18.0 + (gy as f32) * 24.0;
                            if let Some(db) = brush(rt, pal.border) {
                                rt.FillEllipse(&D2D1_ELLIPSE { point: pt_f(dx, dy), radiusX: 1.5, radiusY: 1.5 }, &db);
                            }
                        }
                    }

                    let (pbg_r, pbg_g, pbg_b) = match look.bg {
                        OverlayBgMode::Theme => pal.bg_rgb,
                        OverlayBgMode::AccentTint => {
                            let (ar, ag, ab) = accent_rgb(cfg.accent);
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
                    let p_alpha = (look.opacity.clamp(50, 100) as f32) / 100.0;
                    let p_lum = 0.299 * (pbg_r as f32) + 0.587 * (pbg_g as f32) + 0.114 * (pbg_b as f32);
                    let p_text_col = if p_lum > 145.0 { rgba(20, 20, 28, 1.0) } else { rgba(245, 246, 250, 1.0) };

                    let card_w = 400.0f32.min(cw - 32.0);
                    let card_x = (cx0 + cx1 - card_w) * 0.5;
                    let pv_rc = rect_f(card_x, y + 10.0, card_x + card_w, y + pv_h - 10.0);
                    let pv_r = look.corners.radius_dip().min(20.0);
                    fill_round_rect(rt, pv_rc, pv_r, rgba(pbg_r, pbg_g, pbg_b, p_alpha));
                    match look.border {
                        OverlayBorderStyle::Subtle => stroke_round_rect(rt, pv_rc, pv_r, 1.0, pal.border),
                        OverlayBorderStyle::Accent => stroke_round_rect(rt, pv_rc, pv_r, 1.3, pal.accent),
                        OverlayBorderStyle::None => {}
                    }
                    let sample = if ru { "Привет! Голосовой ввод готов." } else { "Hello! Voice dictation ready." };
                    let pv_fmt = match look.font_size {
                        13 => &gfx.fmt_small,
                        18 => &gfx.fmt_brand,
                        _ => &gfx.fmt_card_title,
                    };
                    draw_text(rt, sample, pv_fmt, rect_f(pv_rc.left + 14.0, pv_rc.top + 6.0, pv_rc.right - 14.0, pv_rc.top + 32.0), p_text_col);
                    if let Some(db) = brush(rt, pal.divider) {
                        rt.DrawLine(pt_f(pv_rc.left + 12.0, pv_rc.bottom - 26.0), pt_f(pv_rc.right - 12.0, pv_rc.bottom - 26.0), &db, 1.0, None);
                    }
                    let fcy = pv_rc.bottom - 13.0;
                    let dot_col = rgba(239, 68, 68, 1.0);
                    match look.indicator {
                        OverlayIndicator::Dot => {
                            if let Some(gb) = brush(rt, rgba(239, 68, 68, 0.28)) {
                                rt.FillEllipse(&D2D1_ELLIPSE { point: pt_f(pv_rc.left + 18.0, fcy), radiusX: 6.0, radiusY: 6.0 }, &gb);
                            }
                            if let Some(db) = brush(rt, dot_col) {
                                rt.FillEllipse(&D2D1_ELLIPSE { point: pt_f(pv_rc.left + 18.0, fcy), radiusX: 3.0, radiusY: 3.0 }, &db);
                            }
                        }
                        OverlayIndicator::Wave => {
                            for (i, bh) in [6.0f32, 11.0, 8.0, 12.0].iter().enumerate() {
                                let bx = pv_rc.left + 13.0 + (i as f32) * 3.3;
                                fill_round_rect(rt, rect_f(bx, fcy - bh * 0.5, bx + 2.0, fcy + bh * 0.5), 1.0, dot_col);
                            }
                        }
                    }
                    draw_text(rt, tr.status_listening, &gfx.fmt_small, rect_f(pv_rc.left + 30.0, pv_rc.bottom - 24.0, pv_rc.left + 110.0, pv_rc.bottom - 2.0), dot_col);
                    let pv_lang = rect_f(pv_rc.right - 106.0, fcy - 8.0, pv_rc.right - 78.0, fcy + 8.0);
                    fill_round_rect(rt, pv_lang, 5.0, pal.surface);
                    draw_text(rt, if ru { "RU" } else { "EN" }, &gfx.fmt_small_center, pv_lang, pal.text_secondary);
                    draw_icon_check(rt, stroke, pv_rc.right - 56.0, fcy, 4.8, pal.accent);
                    draw_icon_close(rt, stroke, pv_rc.right - 36.0, fcy, 4.5, pal.text_muted);
                    draw_icon_settings(rt, stroke, pv_rc.right - 18.0, fcy, 4.8, pal.text_muted);
                    y += pv_h + 10.0;

                    // 1. Theme
                    let th_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, th_rc, tr.title_theme, tr.desc_theme, 234.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    for (i, (tm, lbl)) in [(ThemeMode::System, tr.theme_system), (ThemeMode::Dark, tr.theme_dark), (ThemeMode::Light, tr.theme_light)].iter().enumerate() {
                        let brc = rect_f(cx1 - 222.0 + (i as f32) * 72.0, y + 10.0, cx1 - 156.0 + (i as f32) * 72.0, y + 36.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, cfg.theme == *tm, hover == HitAction::Theme(*tm), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::Theme(*tm) });
                    }
                    y += card_h + gap;

                    // 2. Accent Color
                    let ac_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, ac_rc, tr.title_accent, tr.desc_accent, 260.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    let sw_size = 26.0;
                    let sw_gap = 6.0;
                    let total_sw_w = 7.0 * sw_size + 6.0 * sw_gap;
                    let sw_start_x = cx1 - 14.0 - total_sw_w;
                    let sw_cy = y + card_h * 0.5;
                    for (i, &ac) in AccentColor::PRESETS.iter().enumerate() {
                        let cx = sw_start_x + sw_size * 0.5 + (i as f32) * (sw_size + sw_gap);
                        let sw_rc = rect_f(cx - sw_size * 0.5, sw_cy - sw_size * 0.5, cx + sw_size * 0.5, sw_cy + sw_size * 0.5);
                        let (r, g, b) = accent_rgb(ac);
                        let act = cfg.accent == ac;
                        if act || hover == HitAction::Accent(ac) {
                            if let Some(rb) = brush(rt, if act { pal.text } else { pal.text_muted }) {
                                rt.DrawEllipse(&D2D1_ELLIPSE { point: pt_f(cx, sw_cy), radiusX: sw_size * 0.5, radiusY: sw_size * 0.5 }, &rb, if act { 1.8 } else { 1.2 }, None);
                            }
                        }
                        if let Some(cb) = brush(rt, rgba(r, g, b, 1.0)) {
                            rt.FillEllipse(&D2D1_ELLIPSE { point: pt_f(cx, sw_cy), radiusX: sw_size * 0.5 - 3.0, radiusY: sw_size * 0.5 - 3.0 }, &cb);
                        }
                        if ac == AccentColor::Windows {
                            draw_text(rt, tr.accent_win_hint, &gfx.fmt_small_center, sw_rc, rgba(255, 255, 255, 1.0));
                        }
                        hitboxes.push(HitBox { rc: sw_rc, action: HitAction::Accent(ac) });
                    }
                    let pal_cx = sw_start_x + sw_size * 0.5 + 6.0 * (sw_size + sw_gap);
                    let pal_btn_rc = rect_f(pal_cx - sw_size * 0.5, sw_cy - sw_size * 0.5, pal_cx + sw_size * 0.5, sw_cy + sw_size * 0.5);
                    let is_custom = matches!(cfg.accent, AccentColor::Custom { .. }) || palette_open;
                    draw_icon_palette(rt, pal_cx, sw_cy, sw_size * 0.5, &pal, is_custom, hover == HitAction::TogglePalettePopover);
                    hitboxes.push(HitBox { rc: pal_btn_rc, action: HitAction::TogglePalettePopover });
                    y += card_h + gap;

                    // 3. Overlay Background Color
                    let bg_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(
                        rt,
                        bg_rc,
                        if ru { "Фон текстовой панели" } else { "Overlay background" },
                        if ru { "Цвет фона всплывающей карточки" } else { "Background color of the overlay" },
                        230.0,
                        false,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    let bg_theme_rc = rect_f(cx1 - 216.0, y + 10.0, cx1 - 140.0, y + 36.0);
                    let bg_tint_rc = rect_f(cx1 - 134.0, y + 10.0, cx1 - 56.0, y + 36.0);
                    draw_pill_choice(rt, bg_theme_rc, if ru { "Как тема" } else { "Theme" }, &gfx.fmt_small_center, look.bg == OverlayBgMode::Theme, hover == HitAction::OverlayBg(OverlayBgMode::Theme), &pal);
                    draw_pill_choice(rt, bg_tint_rc, if ru { "Оттенок" } else { "Tinted" }, &gfx.fmt_small_center, look.bg == OverlayBgMode::AccentTint, hover == HitAction::OverlayBg(OverlayBgMode::AccentTint), &pal);
                    hitboxes.push(HitBox { rc: bg_theme_rc, action: HitAction::OverlayBg(OverlayBgMode::Theme) });
                    hitboxes.push(HitBox { rc: bg_tint_rc, action: HitAction::OverlayBg(OverlayBgMode::AccentTint) });

                    let bg_pal_cx = cx1 - 27.0;
                    let bg_pal_cy = y + card_h * 0.5;
                    let bg_pal_rc = rect_f(bg_pal_cx - 13.0, bg_pal_cy - 13.0, bg_pal_cx + 13.0, bg_pal_cy + 13.0);
                    let is_bg_custom = matches!(look.bg, OverlayBgMode::Custom { .. }) || bg_palette_open;
                    draw_icon_palette(rt, bg_pal_cx, bg_pal_cy, 13.0, &pal, is_bg_custom, hover == HitAction::ToggleBgPalettePopover);
                    hitboxes.push(HitBox { rc: bg_pal_rc, action: HitAction::ToggleBgPalettePopover });
                    y += card_h + gap;

                    // 4. Overlay Opacity
                    let op_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(
                        rt,
                        op_rc,
                        if ru { "Прозрачность панели" } else { "Overlay opacity" },
                        if ru { "Степень прозрачности окна диктовки" } else { "Transparency of the overlay" },
                        230.0,
                        false,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    for (i, &(op, lbl)) in [(100u8, "100%"), (92, "92%"), (85, "85%"), (75, "75%")].iter().enumerate() {
                        let brc = rect_f(cx1 - 218.0 + (i as f32) * 52.0, y + 10.0, cx1 - 172.0 + (i as f32) * 52.0, y + 36.0);
                        let act = look.opacity == op || (op == 100 && look.opacity == 96);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, act, hover == HitAction::OverlayOpacity(op), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::OverlayOpacity(op) });
                    }
                    y += card_h + gap;

                    // 5. Overlay Border
                    let bd_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(
                        rt,
                        bd_rc,
                        if ru { "Рамка панели" } else { "Overlay border" },
                        if ru { "Стиль обводки по контуру" } else { "Outline style around the overlay" },
                        224.0,
                        false,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    let bd_opts = [
                        (OverlayBorderStyle::Subtle, if ru { "Обычная" } else { "Subtle" }),
                        (OverlayBorderStyle::Accent, if ru { "Акцент" } else { "Accent" }),
                        (OverlayBorderStyle::None, if ru { "Нет" } else { "None" }),
                    ];
                    for (i, &(bs, lbl)) in bd_opts.iter().enumerate() {
                        let brc = rect_f(cx1 - 212.0 + (i as f32) * 68.0, y + 10.0, cx1 - 150.0 + (i as f32) * 68.0, y + 36.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, look.border == bs, hover == HitAction::OverlayBorder(bs), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::OverlayBorder(bs) });
                    }
                    y += card_h + gap;

                    // 6. Font Size
                    let fs_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(
                        rt,
                        fs_rc,
                        if ru { "Размер текста" } else { "Overlay font size" },
                        if ru { "Крупность шрифта на панели" } else { "Text size inside the overlay" },
                        196.0,
                        false,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    for (i, &(fs, lbl)) in [(13u8, "S (13)"), (15, "M (15)"), (18, "L (18)")].iter().enumerate() {
                        let brc = rect_f(cx1 - 186.0 + (i as f32) * 59.0, y + 10.0, cx1 - 133.0 + (i as f32) * 59.0, y + 36.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, look.font_size == fs, hover == HitAction::OverlayFontSize(fs), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::OverlayFontSize(fs) });
                    }
                    y += card_h + gap;

                    // 7. Corner Radius
                    let cr_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(
                        rt,
                        cr_rc,
                        if ru { "Скругление углов" } else { "Corner radius" },
                        if ru { "Форма углов карточки" } else { "Corner roundness" },
                        224.0,
                        false,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    let cr_opts = [
                        (OverlayCorners::Sharp, if ru { "Острые" } else { "Sharp" }),
                        (OverlayCorners::Medium, if ru { "Средние" } else { "Medium" }),
                        (OverlayCorners::Pill, if ru { "Сильные" } else { "Pill" }),
                    ];
                    for (i, &(c, lbl)) in cr_opts.iter().enumerate() {
                        let brc = rect_f(cx1 - 212.0 + (i as f32) * 68.0, y + 10.0, cx1 - 150.0 + (i as f32) * 68.0, y + 36.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, look.corners == c, hover == HitAction::OverlayCorners(c), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::OverlayCorners(c) });
                    }
                    y += card_h + gap;

                    // 8. Voice Indicator
                    let ind_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(
                        rt,
                        ind_rc,
                        if ru { "Индикатор голоса" } else { "Voice indicator" },
                        if ru { "Пульсирующая точка или эквалайзер" } else { "Pulsing dot or waveform bars" },
                        178.0,
                        false,
                        &gfx.fmt_card_title,
                        &gfx.fmt_card_desc,
                        &pal,
                    );
                    for (i, &(ind, lbl)) in [
                        (OverlayIndicator::Dot, if ru { "Точка" } else { "Dot" }),
                        (OverlayIndicator::Wave, if ru { "Волна" } else { "Wave" }),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let brc = rect_f(cx1 - 166.0 + (i as f32) * 80.0, y + 10.0, cx1 - 92.0 + (i as f32) * 80.0, y + 36.0);
                        draw_pill_choice(rt, brc, lbl, &gfx.fmt_small_center, look.indicator == ind, hover == HitAction::OverlayIndicator(ind), &pal);
                        hitboxes.push(HitBox { rc: brc, action: HitAction::OverlayIndicator(ind) });
                    }

                    // Floating Rounded Color Popover (Accent OR Overlay Background!)
                    if palette_open || bg_palette_open {
                        let is_bg_pop = bg_palette_open;
                        let anchor_rc = if is_bg_pop { bg_rc } else { ac_rc };
                        let pop_w = 220.0;
                        let pop_h = 164.0;
                        let pop_x = (cx1 - pop_w - 6.0).max(cx0);
                        let pop_y = (anchor_rc.bottom + 6.0).min(h - pop_h - 12.0);
                        let prc = rect_f(pop_x, pop_y, pop_x + pop_w, pop_y + pop_h);
                        popover_rect = Some(prc);

                        fill_round_rect(rt, rect_f(prc.left + 2.0, prc.top + 4.0, prc.right + 2.0, prc.bottom + 4.0), 14.0, rgba(0, 0, 0, 0.35));
                        fill_round_rect(rt, prc, 14.0, pal.surface);
                        stroke_round_rect(rt, prc, 14.0, 1.2, pal.border);
                        draw_text(rt, tr.palette_title, &gfx.fmt_small, rect_f(prc.left + 14.0, prc.top + 10.0, prc.right - 14.0, prc.top + 26.0), pal.text_muted);

                        let bg_swatches: &[(u8, u8, u8)] = &[
                            (14, 14, 18), (18, 16, 28), (24, 16, 36), (15, 23, 42), (12, 26, 30), (16, 28, 22),
                            (28, 25, 23), (36, 18, 30), (42, 24, 58), (24, 34, 62), (20, 44, 48), (24, 44, 34),
                            (40, 38, 46), (58, 28, 72), (38, 48, 86), (26, 62, 68), (52, 34, 36), (62, 48, 28),
                            (246, 246, 250), (243, 238, 255), (235, 244, 255), (236, 253, 245), (255, 244, 235), (255, 240, 246),
                        ];
                        let list = if is_bg_pop { bg_swatches } else { PALETTE_COLORS };
                        let cols = 6;
                        let cell = 28.0;
                        let cgap = 5.0;
                        for (idx, &(r, g, b)) in list.iter().enumerate() {
                            let row = idx / cols;
                            let col = idx % cols;
                            let px = prc.left + 14.0 + (col as f32) * (cell + cgap) + cell * 0.5;
                            let py = prc.top + 34.0 + (row as f32) * (cell + cgap) + cell * 0.5;
                            let cell_rc = rect_f(px - cell * 0.5, py - cell * 0.5, px + cell * 0.5, py + cell * 0.5);
                            let act_hit = if is_bg_pop {
                                HitAction::PickBgPopoverColor(r, g, b)
                            } else {
                                HitAction::PickPopoverColor(r, g, b)
                            };
                            let act = if is_bg_pop {
                                look.bg == OverlayBgMode::Custom { r, g, b }
                            } else {
                                cfg.accent == AccentColor::Custom { r, g, b }
                            };
                            let hov = hover == act_hit;
                            if act || hov {
                                if let Some(rb) = brush(rt, pal.text) {
                                    rt.DrawEllipse(&D2D1_ELLIPSE { point: pt_f(px, py), radiusX: cell * 0.5 - 1.0, radiusY: cell * 0.5 - 1.0 }, &rb, 1.6, None);
                                }
                            }
                            if let Some(cb) = brush(rt, rgba(r, g, b, 1.0)) {
                                rt.FillEllipse(&D2D1_ELLIPSE { point: pt_f(px, py), radiusX: cell * 0.5 - 3.5, radiusY: cell * 0.5 - 3.5 }, &cb);
                            }
                            hitboxes.push(HitBox { rc: cell_rc, action: act_hit });
                        }
                    }
                    content_end_y = 0.0;
                }
                SettingsTab::Commands => {
                    let card_h = 56.0;
                    let gap = 10.0;

                    let vs_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, vs_rc, tr.title_voice_send, tr.desc_voice_send, 96.0, hover == HitAction::ToggleVoiceSend, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    draw_text(rt, if cfg.voice_send_enabled { tr.on_label } else { tr.off_label }, &gfx.fmt_small, rect_f(cx1 - 92.0, y + 18.0, cx1 - 54.0, y + 38.0), pal.text_muted);
                    draw_toggle_switch(rt, rect_f(cx1 - 52.0, y + 18.0, cx1 - 14.0, y + 38.0), cfg.voice_send_enabled, &pal);
                    hitboxes.push(HitBox { rc: vs_rc, action: HitAction::ToggleVoiceSend });
                    y += card_h + gap;

                    let kw_card = rect_f(cx0, y, cx1, y + card_h);
                    let kw_title = if cfg.ui_language == UiLanguage::Ru { "Кодовые слова" } else { "Trigger keywords" };
                    let kw_desc = if cfg.ui_language == UiLanguage::Ru {
                        "Слова через запятую, кликните на поле чтобы изменить"
                    } else {
                        "Comma-separated words, click the field to edit"
                    };
                    let kw_hov = hover == HitAction::EditKeywords;
                    draw_setting_card_shell(rt, kw_card, kw_title, kw_desc, 246.0, kw_hov, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    let kw_box = rect_f(cx1 - 234.0, y + 12.0, cx1 - 14.0, y + 44.0);
                    fill_round_rect(rt, kw_box, 8.0, pal.input_bg);
                    stroke_round_rect(
                        rt,
                        kw_box,
                        8.0,
                        1.0,
                        if editing_kw || kw_hov { pal.accent } else { pal.border },
                    );
                    if !editing_kw {
                        if cfg.voice_send_words.trim().is_empty() {
                            let empty_lbl = if cfg.ui_language == UiLanguage::Ru { "отправить, send" } else { "send, submit" };
                            draw_text(rt, empty_lbl, &gfx.fmt_small, rect_f(kw_box.left + 10.0, kw_box.top, kw_box.right - 10.0, kw_box.bottom), pal.text_muted);
                        } else {
                            draw_text(rt, &cfg.voice_send_words, &gfx.fmt_small, rect_f(kw_box.left + 10.0, kw_box.top, kw_box.right - 10.0, kw_box.bottom), pal.text);
                        }
                        hitboxes.push(HitBox { rc: kw_box, action: HitAction::EditKeywords });
                    }
                    y += card_h + gap;

                    let ent_card = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, ent_card, tr.title_voice_send_enter, tr.desc_voice_send_enter, 96.0, hover == HitAction::ToggleVoiceSendEnter, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    draw_text(rt, if cfg.voice_send_enter { tr.on_label } else { tr.off_label }, &gfx.fmt_small, rect_f(cx1 - 92.0, y + 18.0, cx1 - 54.0, y + 38.0), pal.text_muted);
                    draw_toggle_switch(rt, rect_f(cx1 - 52.0, y + 18.0, cx1 - 14.0, y + 38.0), cfg.voice_send_enter, &pal);
                    hitboxes.push(HitBox { rc: ent_card, action: HitAction::ToggleVoiceSendEnter });
                    y += card_h + gap;

                    let hdr_rc = rect_f(cx0, y, cx1, y + card_h);
                    draw_setting_card_shell(rt, hdr_rc, tr.title_app_targets, tr.desc_app_targets, 154.0, false, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);
                    let add_rc = rect_f(cx1 - 140.0, y + 14.0, cx1 - 14.0, y + 42.0);
                    draw_pill_choice(rt, add_rc, tr.add_app_hint, &gfx.fmt_small_center, picking_window, hover == HitAction::OpenWindowPicker, &pal);
                    hitboxes.push(HitBox { rc: add_rc, action: HitAction::OpenWindowPicker });
                    y += card_h + gap;

                    if picking_window {
                        draw_text(rt, tr.pick_window_title, &gfx.fmt_small, rect_f(cx0, y, cx1, y + 18.0), pal.text_secondary);
                        y += 22.0;
                        for (i, win) in open_windows.iter().take(7).enumerate() {
                            let wrc = rect_f(cx0, y, cx1, y + 34.0);
                            let hov = hover == HitAction::PickRunningWindow(i);
                            fill_round_rect(rt, wrc, 8.0, if hov { pal.accent_soft } else { pal.surface });
                            stroke_round_rect(rt, wrc, 8.0, 1.0, if hov { pal.accent } else { pal.border });
                            let title_short = if win.title.chars().count() > 46 {
                                format!("{}…", win.title.chars().take(46).collect::<String>())
                            } else {
                                win.title.clone()
                            };
                            draw_text(rt, &format!("{}  ({})", title_short, win.process_name), &gfx.fmt_small, rect_f(cx0 + 12.0, y, cx1 - 12.0, y + 34.0), pal.text);
                            hitboxes.push(HitBox { rc: wrc, action: HitAction::PickRunningWindow(i) });
                            y += 38.0;
                        }
                    } else if cfg.app_targets.is_empty() {
                        draw_text(rt, tr.apps_empty, &gfx.fmt_small, rect_f(cx0, y + 12.0, cx1, y + 48.0), pal.text_muted);
                        y += 56.0;
                    } else {
                        for (i, t) in cfg.app_targets.iter().enumerate() {
                            let rrc = rect_f(cx0, y, cx1, y + 52.0);
                            fill_round_rect(rt, rrc, 10.0, pal.surface);
                            stroke_round_rect(rt, rrc, 10.0, 1.0, pal.border);

                            draw_text(rt, &t.display_name, &gfx.fmt_card_title, rect_f(cx0 + 14.0, y + 6.0, cx0 + 170.0, y + 26.0), pal.text);
                            draw_text(rt, &t.process_name, &gfx.fmt_card_desc, rect_f(cx0 + 14.0, y + 26.0, cx0 + 170.0, y + 44.0), pal.text_muted);

                            let hk_rc = rect_f(cx1 - 310.0, y + 12.0, cx1 - 196.0, y + 40.0);
                            let is_rec = rec_hk && rec_target_idx == Some(i);
                            draw_pill_choice(rt, hk_rc, &if is_rec { "...".to_string() } else { t.hotkey.label() }, &gfx.fmt_small_center, is_rec, hover == HitAction::RecordTargetHotkey(i), &pal);
                            hitboxes.push(HitBox { rc: hk_rc, action: HitAction::RecordTargetHotkey(i) });

                            let ent_rc = rect_f(cx1 - 188.0, y + 12.0, cx1 - 128.0, y + 40.0);
                            draw_pill_choice(rt, ent_rc, tr.btn_enter_short, &gfx.fmt_small_center, t.press_enter, hover == HitAction::ToggleTargetEnter(i), &pal);
                            hitboxes.push(HitBox { rc: ent_rc, action: HitAction::ToggleTargetEnter(i) });

                            let ret_rc = rect_f(cx1 - 120.0, y + 12.0, cx1 - 46.0, y + 40.0);
                            draw_pill_choice(rt, ret_rc, tr.btn_return_short, &gfx.fmt_small_center, t.return_focus, hover == HitAction::ToggleTargetReturn(i), &pal);
                            hitboxes.push(HitBox { rc: ret_rc, action: HitAction::ToggleTargetReturn(i) });

                            let del_rc = rect_f(cx1 - 38.0, y + 12.0, cx1 - 10.0, y + 40.0);
                            let del_hov = hover == HitAction::RemoveTarget(i);
                            fill_round_rect(rt, del_rc, 7.0, if del_hov { rgba(220, 38, 38, 0.25) } else { pal.bg });
                            draw_icon_close(rt, stroke, (del_rc.left + del_rc.right) * 0.5, (del_rc.top + del_rc.bottom) * 0.5, 5.5, if del_hov { rgba(239, 68, 68, 1.0) } else { pal.text_muted });
                            hitboxes.push(HitBox { rc: del_rc, action: HitAction::RemoveTarget(i) });

                            y += 60.0;
                        }
                    }
                    content_end_y = y + scroll_y + 16.0;
                }
                SettingsTab::History => {
                    let header_y = 76.0;
                    let card_h = 56.0;
                    let toggle_rc = rect_f(cx0, header_y, cx1, header_y + card_h);
                    draw_setting_card_shell(rt, toggle_rc, tr.title_save_history, tr.desc_save_history, 290.0, hover == HitAction::ToggleSaveHistory, &gfx.fmt_card_title, &gfx.fmt_card_desc, &pal);

                    let limits: &[(usize, &str)] = &[(50, "50"), (100, "100"), (250, "250"), (500, "500"), (0, "∞")];
                    let mut lx = cx1 - 282.0;
                    for &(lim, lbl) in limits {
                        let pw = if lim == 0 { 30.0 } else if lim < 100 { 34.0 } else { 40.0 };
                        let lrc = rect_f(lx, header_y + 15.0, lx + pw, header_y + 41.0);
                        draw_pill_choice(
                            rt,
                            lrc,
                            lbl,
                            &gfx.fmt_small_center,
                            cfg.history_limit == lim,
                            hover == HitAction::HistoryLimit(lim),
                            &pal,
                        );
                        hitboxes.push(HitBox { rc: lrc, action: HitAction::HistoryLimit(lim) });
                        lx += pw + 4.0;
                    }

                    let sw_rc = rect_f(cx1 - 56.0, header_y + 14.0, cx1 - 10.0, header_y + 42.0);
                    draw_toggle_switch(rt, rect_f(cx1 - 52.0, header_y + 18.0, cx1 - 14.0, header_y + 38.0), cfg.save_history, &pal);
                    hitboxes.push(HitBox { rc: sw_rc, action: HitAction::ToggleSaveHistory });
                    hitboxes.push(HitBox { rc: rect_f(cx0, header_y, cx1 - 288.0, header_y + card_h), action: HitAction::ToggleSaveHistory });

                    let search_frame = rect_f(cx0, 144.0, cx1 - 104.0, 180.0);
                    let srch_hov = hover == HitAction::EditSearch;
                    fill_round_rect(rt, search_frame, 8.0, pal.input_bg);
                    stroke_round_rect(
                        rt,
                        search_frame,
                        8.0,
                        1.0,
                        if editing_srch || srch_hov { pal.accent } else { pal.border },
                    );
                    if !editing_srch {
                        if query.is_empty() {
                            draw_text(rt, tr.search_placeholder, &gfx.fmt_small, rect_f(cx0 + 10.0, search_frame.top, search_frame.right - 8.0, search_frame.bottom), pal.text_muted);
                        } else {
                            draw_text(rt, &query, &gfx.fmt_small, rect_f(cx0 + 10.0, search_frame.top, search_frame.right - 8.0, search_frame.bottom), pal.text);
                        }
                        hitboxes.push(HitBox { rc: search_frame, action: HitAction::EditSearch });
                    }

                    let clear_rc = rect_f(cx1 - 94.0, search_frame.top, cx1, search_frame.bottom);
                    let clear_hov = hover == HitAction::ClearHistory;
                    fill_round_rect(rt, clear_rc, 8.0, if clear_hov { rgba(220, 38, 38, 0.25) } else { pal.surface });
                    stroke_round_rect(rt, clear_rc, 8.0, 1.0, if clear_hov { rgba(239, 68, 68, 0.8) } else { pal.border });
                    draw_text(rt, tr.clear_history, &gfx.fmt_small_center, clear_rc, rgba(239, 68, 68, 1.0));
                    hitboxes.push(HitBox { rc: clear_rc, action: HitAction::ClearHistory });

                    let list_top = 192.0;
                    let list_clip = rect_f(cx0 - 2.0, list_top, cx1 + 2.0, h - 8.0);
                    rt.PushAxisAlignedClip(&list_clip, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

                    let mut ly = list_top - scroll_y;
                    if history_entries.is_empty() {
                        let msg = if !cfg.save_history {
                            tr.hist_disabled
                        } else if !query.is_empty() {
                            tr.hist_not_found
                        } else {
                            tr.hist_empty
                        };
                        let mid_x = (cx0 + cx1) * 0.5;
                        let mid_y = (list_top + h - 24.0) * 0.5;
                        draw_icon_history(rt, stroke, mid_x, mid_y - 24.0, 15.0, pal.text_muted);
                        draw_text(
                            rt,
                            msg,
                            &gfx.fmt_empty,
                            rect_f(cx0, mid_y + 2.0, cx1, mid_y + 34.0),
                            pal.text_muted,
                        );
                        ly = list_top;
                    } else {
                        let text_w = (cx1 - cx0 - 122.0).max(160.0);
                        let (_, one_line_h) = gfx.d2d.measure_text("Ag", &gfx.fmt_card_wrap, 200.0, 100.0);
                        let two_lines_h = (one_line_h * 2.0).floor().max(30.0);
                        for (idx, (eid, time_lbl, lang, text, is_pinned)) in history_entries.iter().enumerate() {
                            let is_expanded = expanded_id == Some(*eid);
                            let (_, full_h) = gfx.d2d.measure_text(text, &gfx.fmt_card_wrap, text_w, 2000.0);
                            let is_long = full_h > two_lines_h + 4.0;
                            let visible_text_h = if is_expanded {
                                full_h.ceil().max(22.0)
                            } else if is_long {
                                two_lines_h
                            } else {
                                full_h.ceil().max(22.0)
                            };
                            let row_h = 34.0 + visible_text_h + if is_long { 18.0 } else { 8.0 };

                            if ly + row_h >= list_top && ly <= h {
                                let row_rc = rect_f(cx0, ly, cx1, ly + row_h);
                                let row_hov = hover == HitAction::ToggleExpandHistory(idx);
                                fill_round_rect(rt, row_rc, 10.0, if row_hov { pal.surface_hover } else { pal.surface });
                                stroke_round_rect(
                                    rt,
                                    row_rc,
                                    10.0,
                                    1.0,
                                    if *is_pinned || is_expanded || row_hov { pal.accent } else { pal.border },
                                );
                                if *is_pinned {
                                    fill_round_rect(rt, rect_f(cx0 + 2.0, ly + 8.0, cx0 + 5.0, ly + row_h - 8.0), 1.5, pal.accent);
                                }

                                draw_text(rt, time_lbl, &gfx.fmt_small, rect_f(cx0 + 14.0, ly + 6.0, cx0 + 96.0, ly + 22.0), pal.text_muted);
                                let lang_rc = rect_f(cx0 + 98.0, ly + 6.0, cx0 + 128.0, ly + 22.0);
                                fill_round_rect(rt, lang_rc, 4.0, pal.accent_soft);
                                draw_text(rt, lang, &gfx.fmt_small_center, lang_rc, pal.accent);

                                let text_rc = rect_f(
                                    cx0 + 14.0,
                                    ly + 28.0,
                                    cx0 + 14.0 + text_w,
                                    ly + 28.0 + visible_text_h,
                                );
                                rt.PushAxisAlignedClip(&text_rc, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                                draw_text(rt, text, &gfx.fmt_card_wrap, text_rc, pal.text);
                                rt.PopAxisAlignedClip();

                                if is_long {
                                    let hint = if is_expanded {
                                        if cfg.ui_language == UiLanguage::Ru { "Свернуть ▲" } else { "Collapse ▲" }
                                    } else {
                                        if cfg.ui_language == UiLanguage::Ru { "Показать полностью ▼" } else { "Show full text ▼" }
                                    };
                                    draw_text(
                                        rt,
                                        hint,
                                        &gfx.fmt_small,
                                        rect_f(cx0 + 14.0, ly + row_h - 19.0, cx0 + 180.0, ly + row_h - 3.0),
                                        pal.accent,
                                    );
                                }

                                let click_rc = rect_f(
                                    cx0,
                                    ly.max(list_top),
                                    cx1 - 106.0,
                                    (ly + row_h).min(h - 8.0),
                                );
                                if click_rc.bottom > click_rc.top {
                                    hitboxes.push(HitBox { rc: click_rc, action: HitAction::ToggleExpandHistory(idx) });
                                }

                                let btn_top = ly + 12.0;
                                let (pin_rc, cpy_rc, del_rc_opt) = if *is_pinned {
                                    (
                                        rect_f(cx1 - 68.0, btn_top, cx1 - 42.0, btn_top + 26.0),
                                        rect_f(cx1 - 36.0, btn_top, cx1 - 10.0, btn_top + 26.0),
                                        None,
                                    )
                                } else {
                                    (
                                        rect_f(cx1 - 100.0, btn_top, cx1 - 74.0, btn_top + 26.0),
                                        rect_f(cx1 - 68.0, btn_top, cx1 - 42.0, btn_top + 26.0),
                                        Some(rect_f(cx1 - 36.0, btn_top, cx1 - 10.0, btn_top + 26.0)),
                                    )
                                };

                                let pin_hov = hover == HitAction::PinHistory(idx);
                                fill_round_rect(
                                    rt,
                                    pin_rc,
                                    6.0,
                                    if *is_pinned { pal.accent_soft } else if pin_hov { pal.surface_hover } else { pal.bg },
                                );
                                draw_icon_star(
                                    rt,
                                    &gfx.d2d.factory,
                                    stroke,
                                    (pin_rc.left + pin_rc.right) * 0.5,
                                    (pin_rc.top + pin_rc.bottom) * 0.5,
                                    6.4,
                                    if *is_pinned || pin_hov { pal.accent } else { pal.text_muted },
                                    *is_pinned,
                                );

                                let is_copied = copied_id == Some(*eid);
                                let cpy_hov = hover == HitAction::CopyHistory(idx);
                                fill_round_rect(
                                    rt,
                                    cpy_rc,
                                    6.0,
                                    if is_copied { pal.accent_soft } else if cpy_hov { pal.surface_hover } else { pal.bg },
                                );
                                if is_copied {
                                    stroke_round_rect(rt, cpy_rc, 6.0, 1.0, pal.accent);
                                    draw_icon_check(
                                        rt,
                                        stroke,
                                        (cpy_rc.left + cpy_rc.right) * 0.5,
                                        (cpy_rc.top + cpy_rc.bottom) * 0.5,
                                        5.8,
                                        pal.accent,
                                    );
                                } else {
                                    draw_icon_copy(
                                        rt,
                                        stroke,
                                        (cpy_rc.left + cpy_rc.right) * 0.5,
                                        (cpy_rc.top + cpy_rc.bottom) * 0.5,
                                        5.8,
                                        if cpy_hov { pal.accent } else { pal.text_secondary },
                                    );
                                }

                                if let Some(del_rc) = del_rc_opt {
                                    let del_hov = hover == HitAction::DeleteHistory(idx);
                                    fill_round_rect(
                                        rt,
                                        del_rc,
                                        6.0,
                                        if del_hov { rgba(220, 38, 38, 0.25) } else { pal.bg },
                                    );
                                    draw_icon_close(
                                        rt,
                                        stroke,
                                        (del_rc.left + del_rc.right) * 0.5,
                                        (del_rc.top + del_rc.bottom) * 0.5,
                                        5.2,
                                        if del_hov { rgba(239, 68, 68, 1.0) } else { pal.text_muted },
                                    );
                                    if btn_top >= list_top - 4.0 && btn_top + 26.0 <= h {
                                        hitboxes.push(HitBox { rc: del_rc, action: HitAction::DeleteHistory(idx) });
                                    }
                                }

                                if btn_top >= list_top - 4.0 && btn_top + 26.0 <= h {
                                    hitboxes.push(HitBox { rc: pin_rc, action: HitAction::PinHistory(idx) });
                                    hitboxes.push(HitBox { rc: cpy_rc, action: HitAction::CopyHistory(idx) });
                                }
                            }
                            ly += row_h + 8.0;
                        }
                    }

                    rt.PopAxisAlignedClip();
                    content_end_y = ly + scroll_y + 12.0;
                }
            }

            rt.PopAxisAlignedClip();

            if hover == HitAction::Punct(PunctuationMode::VoiceCommands) {
                if let Some(hb) = hitboxes.iter().find(|h| h.action == hover) {
                    let rows: &[(&str, &str, &str)] = if cfg.ui_language == UiLanguage::Ru {
                        &[
                            (".", "точка", "dot / period"),
                            (",", "запятая", "comma"),
                            ("?", "знак вопроса", "question mark"),
                            ("!", "восклицательный знак", "exclamation mark"),
                            (":", "двоеточие", "colon"),
                            (";", "точка с запятой", "semicolon"),
                            ("↵", "новая строка / абзац", "new line"),
                        ]
                    } else {
                        &[
                            (".", "dot / period", ""),
                            (",", "comma", ""),
                            ("?", "question mark", ""),
                            ("!", "exclamation mark", ""),
                            (":", "colon", ""),
                            (";", "semicolon", ""),
                            ("↵", "new line / paragraph", ""),
                        ]
                    };
                    let header_lbl = if cfg.ui_language == UiLanguage::Ru {
                        "ГОЛОСОВЫЕ КОМАНДЫ"
                    } else {
                        "VOICE COMMANDS"
                    };
                    let row_h = 25.0f32;
                    let tip_w = if cfg.ui_language == UiLanguage::Ru {
                        356.0f32
                    } else {
                        250.0f32
                    }
                    .min(w - SIDEBAR_W - 36.0);
                    let tip_h = 34.0 + (rows.len() as f32) * row_h + 10.0;
                    let tx = (hb.rc.right - tip_w).clamp(SIDEBAR_W + 18.0, w - tip_w - 18.0);
                    let ty = (hb.rc.bottom + 8.0).min(h - tip_h - 12.0);
                    let tip_rc = rect_f(tx, ty, tx + tip_w, ty + tip_h);

                    fill_round_rect(
                        rt,
                        rect_f(tx + 2.0, ty + 4.0, tx + tip_w + 2.0, ty + tip_h + 4.0),
                        12.0,
                        rgba(0, 0, 0, 0.38),
                    );
                    fill_round_rect(rt, tip_rc, 12.0, pal.surface);
                    stroke_round_rect(rt, tip_rc, 12.0, 1.1, pal.accent);

                    draw_text(
                        rt,
                        header_lbl,
                        &gfx.fmt_small,
                        rect_f(tx + 14.0, ty + 9.0, tx + tip_w - 14.0, ty + 25.0),
                        pal.text_muted,
                    );
                    if let Some(db) = brush(rt, pal.divider) {
                        rt.DrawLine(pt_f(tx + 12.0, ty + 29.0), pt_f(tx + tip_w - 12.0, ty + 29.0), &db, 1.0, None);
                    }

                    for (idx, &(sym, primary, alias)) in rows.iter().enumerate() {
                        let ry = ty + 35.0 + (idx as f32) * row_h;
                        let badge_rc = rect_f(tx + 14.0, ry + 2.0, tx + 38.0, ry + 21.0);
                        fill_round_rect(rt, badge_rc, 5.0, pal.accent_soft);
                        draw_text(rt, sym, &gfx.fmt_btn, badge_rc, pal.accent);

                        if alias.is_empty() {
                            draw_text(
                                rt,
                                primary,
                                &gfx.fmt_small,
                                rect_f(tx + 48.0, ry, tx + tip_w - 14.0, ry + 23.0),
                                pal.text,
                            );
                        } else {
                            draw_text(
                                rt,
                                primary,
                                &gfx.fmt_small,
                                rect_f(tx + 48.0, ry, tx + 214.0, ry + 23.0),
                                pal.text,
                            );
                            draw_text(
                                rt,
                                alias,
                                &gfx.fmt_small,
                                rect_f(tx + 218.0, ry, tx + tip_w - 12.0, ry + 23.0),
                                pal.text_muted,
                            );
                        }
                    }
                }
            } else {
                let tooltip_msg: Option<&str> = match hover {
                    HitAction::Mode(ActivationMode::Toggle) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Нажать для старта, нажать снова для вставки"
                    } else {
                        "Tap to start, tap again to insert"
                    }),
                    HitAction::Mode(ActivationMode::PushToTalk) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Запись пока удерживается клавиша"
                    } else {
                        "Records while holding the key"
                    }),
                    HitAction::Lang(LanguageMode::Ru) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Русская речь + частые английские слова (GitHub, OpenAI)"
                    } else {
                        "Russian speech + common English words (GitHub, OpenAI)"
                    }),
                    HitAction::Lang(LanguageMode::Auto) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Автоопределение RU / EN"
                    } else {
                        "Auto-detect RU / EN"
                    }),
                    HitAction::Lang(LanguageMode::En) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Только английский язык"
                    } else {
                        "English only"
                    }),
                    HitAction::Punct(PunctuationMode::Auto) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Знаки препинания от модели"
                    } else {
                        "Automatic model punctuation"
                    }),
                    HitAction::Punct(PunctuationMode::Off) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Без знаков препинания"
                    } else {
                        "No punctuation"
                    }),
                    HitAction::Paste(PasteMethod::DirectType) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "+ Вообще не трогает буфер обмена\n- Медленнее на длинном тексте, переносы могут нажимать Enter"
                    } else {
                        "+ Never touches your clipboard\n- Slower on long text, line breaks may trigger Enter"
                    }),
                    HitAction::Paste(PasteMethod::Clipboard) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "+ Мгновенно, корректные переносы строк, скрыто от Win+V\n- Перезатирает картинки и файлы в буфере"
                    } else {
                        "+ Instant paste with line breaks, hidden from Win+V\n- Overwrites images and files in clipboard"
                    }),
                    HitAction::RecordHotkey => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Кликните и нажмите нужную клавишу"
                    } else {
                        "Click and press any key"
                    }),
                    HitAction::ToggleVoiceSend => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Слово в конце фразы сразу вставляет текст"
                    } else {
                        "Keyword at the end inserts immediately"
                    }),
                    HitAction::EditKeywords => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Кликните, чтобы изменить слова через запятую"
                    } else {
                        "Click to edit comma-separated keywords"
                    }),
                    HitAction::ToggleVoiceSendEnter => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Автоматически нажимает Enter после отправки"
                    } else {
                        "Automatically presses Enter after sending"
                    }),
                    HitAction::OpenWindowPicker => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Привязать бинд к выбранному окну"
                    } else {
                        "Bind a hotkey to a specific window"
                    }),
                    HitAction::ToggleTargetEnter(_) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Нажимать Enter после вставки"
                    } else {
                        "Press Enter after inserting"
                    }),
                    HitAction::ToggleTargetReturn(_) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Возвращать фокус в предыдущее окно"
                    } else {
                        "Return focus to previous window"
                    }),
                    HitAction::TogglePalettePopover => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Палитра акцентных цветов"
                    } else {
                        "Custom accent palette"
                    }),
                    HitAction::ResetAllDefaults => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Сбросить все настройки по умолчанию"
                    } else {
                        "Reset all settings to defaults"
                    }),
                    HitAction::HistoryLimit(0) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Без ограничения"
                    } else {
                        "Unlimited"
                    }),
                    HitAction::HistoryLimit(_) => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Лимит записей в истории"
                    } else {
                        "History entry limit"
                    }),
                    HitAction::VersionBadge => Some(if cfg.ui_language == UiLanguage::Ru {
                        concat!("Сборка: ", env!("ZOR_BUILD_DATE"), " · GitHub")
                    } else {
                        concat!("Build: ", env!("ZOR_BUILD_DATE"), " · GitHub")
                    }),
                    HitAction::TriggerUpdate => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Скачать новую версию и перезапустить ZOR"
                    } else {
                        "Download the latest version and restart ZOR"
                    }),
                    HitAction::RecordSecondaryHotkey => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Добавить второй бинд (например, кнопка мыши)"
                    } else {
                        "Add a second bind (e.g. a mouse button)"
                    }),
                    HitAction::ClearSecondaryHotkey => Some(if cfg.ui_language == UiLanguage::Ru {
                        "Убрать доп. бинд"
                    } else {
                        "Clear secondary bind"
                    }),
                    _ => None,
                };
                if let Some(tip) = tooltip_msg {
                    if let Some(hb) = hitboxes.iter().find(|h| h.action == hover) {
                        let max_tip_w = 370.0f32.min(w - SIDEBAR_W - 36.0);
                        let (mw, _) = gfx.d2d.measure_text(tip, &gfx.fmt_card_wrap, max_tip_w - 22.0, 120.0);
                        let tip_w = (mw.ceil() + 24.0).clamp(48.0, max_tip_w);
                        let (_, th) = gfx.d2d.measure_text(tip, &gfx.fmt_card_wrap, tip_w - 22.0, 120.0);
                        let tip_h = (th.ceil() + 14.0).clamp(30.0, 84.0);
                        let min_tx = if matches!(hover, HitAction::VersionBadge | HitAction::TriggerUpdate) { 12.0 } else { SIDEBAR_W + 18.0 };
                        let tx = ((hb.rc.left + hb.rc.right - tip_w) * 0.5).clamp(min_tx, w - tip_w - 18.0);
                        let prefer_above = matches!(hover, HitAction::HistoryLimit(_) | HitAction::TriggerUpdate);
                        let ty = if prefer_above {
                            (hb.rc.top - tip_h - 8.0).max(12.0)
                        } else {
                            (hb.rc.bottom + 6.0).min(h - tip_h - 12.0)
                        };
                        let tip_rc = rect_f(tx, ty, tx + tip_w, ty + tip_h);
                        fill_round_rect(rt, rect_f(tx + 1.0, ty + 3.0, tx + tip_w + 1.0, ty + tip_h + 3.0), 10.0, rgba(0, 0, 0, 0.35));
                        fill_round_rect(rt, tip_rc, 10.0, pal.surface);
                        stroke_round_rect(rt, tip_rc, 10.0, 1.0, pal.accent);
                        draw_text(
                            rt,
                            tip,
                            &gfx.fmt_card_wrap,
                            rect_f(tx + 11.0, ty + 7.0, tx + tip_w - 11.0, ty + tip_h - 7.0),
                            pal.text,
                        );
                    }
                }
            }

            if let Some(ref msg) = toast_text {
                let tw = (msg.chars().count() as f32 * 7.8 + 46.0).clamp(150.0, 320.0);
                let th = 34.0;
                let trc = rect_f(w - tw - 18.0, h - th - 16.0, w - 18.0, h - 16.0);
                fill_round_rect(rt, rect_f(trc.left + 1.0, trc.top + 3.0, trc.right + 1.0, trc.bottom + 3.0), 10.0, rgba(0, 0, 0, 0.3));
                fill_round_rect(rt, trc, 10.0, pal.surface);
                stroke_round_rect(rt, trc, 10.0, 1.2, pal.accent);
                draw_icon_check(rt, stroke, trc.left + 18.0, trc.top + th * 0.5, 5.5, pal.accent);
                draw_text(rt, msg, &gfx.fmt_small, rect_f(trc.left + 32.0, trc.top, trc.right - 12.0, trc.bottom), pal.text);
            }

            if rt.EndDraw(None, None).is_err() {
                gfx.rt = None;
            }
        }

        st.max_scroll_y = (content_end_y - h).max(0.0);
        st.hitboxes = hitboxes;
        st.popover_rect = popover_rect;
    });

    unsafe {
        EndPaint(hwnd, &ps);
    }
}
