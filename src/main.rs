#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod asr;
mod audio;
mod config;
mod d2d;
mod history;
mod i18n;
mod overlay;
mod paste;
mod settings_win;
mod system;
mod theme;

use asr::{AsrEngine, LiveUpdate, SessionResult, run_live_session};
use audio::{AudioChunk, MicRecorder};
use config::{ActivationMode, AppConfig, AppTargetBinding, CustomHotkey, PasteMethod, UiLanguage};
use history::HistoryStore;
use overlay::{
    OverlayWindow, WM_OVERLAY_CANCEL, WM_OVERLAY_COPY, WM_OVERLAY_CYCLE_LANG,
    WM_OVERLAY_GEOM_CHANGED, WM_OVERLAY_INSERT, WM_OVERLAY_OPEN_SETTINGS, WM_OVERLAY_PAUSE_RESUME,
};
use settings_win::{
    SettingsTab, SettingsWindow, WM_SETTINGS_CONFIG_CHANGED, WM_SETTINGS_HISTORY_CLEAR,
    WM_SETTINGS_HISTORY_COPY, WM_SETTINGS_RECORD_HOTKEY, WM_SETTINGS_START_UPDATE,
};
use std::cell::RefCell;
use std::ptr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU,
    VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DispatchMessageW, FindWindowW, GetCursorPos, GetForegroundWindow,
    GetMessageW, HHOOK, HICON, KBDLLHOOKSTRUCT, KillTimer, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    MSG, MSLLHOOKSTRUCT, PostMessageW, PostQuitMessage, RegisterClassExW, SetForegroundWindow,
    SetTimer, SetWindowsHookExW, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
    TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_DESTROY, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_TIMER, WM_USER, WM_XBUTTONDOWN, WM_XBUTTONUP, WNDCLASSEXW,
};

const WM_TRAY: u32 = WM_USER + 1;
const WM_HOTKEY_DOWN: u32 = WM_USER + 2;
const WM_HOTKEY_UP: u32 = WM_USER + 3;
const WM_HOTKEY_CANCEL: u32 = WM_USER + 4;
const WM_ASR_EVENT: u32 = WM_USER + 5;
const WM_HOTKEY_RECORDED: u32 = WM_USER + 6;
const WM_BRING_TO_FRONT: u32 = WM_USER + 90;
const WM_UPDATE_FOUND: u32 = WM_USER + 91;
const WM_UPDATE_READY_EXIT: u32 = WM_USER + 92;
const WM_UPDATE_FAILED: u32 = WM_USER + 93;

const TIMER_PULSE_ID: usize = 1;
const TIMER_IDLE_UPDATE_ID: usize = 2;
const TIMER_UPDATE_CHECK_ID: usize = 3;

const STOP_INSERT: u8 = 0;
const STOP_CANCEL: u8 = 1;
const STOP_PAUSE: u8 = 2;
const STOP_SWITCH_LANG: u8 = 3;

const CMD_OPEN_SETTINGS: usize = 1001;
const CMD_OPEN_HISTORY: usize = 1002;
const CMD_RESET_OVERLAY: usize = 1003;
const CMD_EXIT: usize = 1099;

enum WorkerMsg {
    Live { sid: u64, update: LiveUpdate },
    Finished { sid: u64, res: SessionResult, action: u8 },
}

struct ActiveRecording {
    _mic: MicRecorder,
    stop_action: Arc<AtomicU8>,
}

struct AppState {
    main_hwnd: HWND,
    overlay: OverlayWindow,
    settings: SettingsWindow,
    config: AppConfig,
    history: HistoryStore,
    engine: Arc<AsrEngine>,
    recording: Option<ActiveRecording>,
    session_id: u64,
    pending_stop_action: Option<Arc<AtomicU8>>,
    target_hwnd: isize,
    return_hwnd: Option<isize>,
    active_binding: Option<AppTargetBinding>,
    voice_send_triggered: bool,
    draft_prefix: String,
    last_detected_lang: String,
    worker_tx: Sender<WorkerMsg>,
    worker_rx: Receiver<WorkerMsg>,
    available_update: Option<system::UpdateInfo>,
    auto_update_started: bool,
    last_update_check: std::time::Instant,
    tray_icon: HICON,
    big_icon: HICON,
}

struct HookShared {
    main_hwnd: isize,
    overlay_hwnd: isize,
    hotkey: CustomHotkey,
    secondary_hotkey: Option<CustomHotkey>,
    target_hotkeys: Vec<CustomHotkey>,
    combo_active: bool,
    active_combo_hotkey: Option<CustomHotkey>,
    is_recording: bool,
    is_paused: bool,
    ctrl_c_copies: bool,
    recording_hotkey: bool,
    captured_hotkey: Option<CustomHotkey>,
}

static PENDING_UPDATE: Mutex<Option<system::UpdateInfo>> = Mutex::new(None);

static HOOK_SHARED: Mutex<HookShared> = Mutex::new(HookShared {
    main_hwnd: 0,
    overlay_hwnd: 0,
    hotkey: CustomHotkey::CTRL_SPACE,
    secondary_hotkey: None,
    target_hotkeys: Vec::new(),
    combo_active: false,
    active_combo_hotkey: None,
    is_recording: false,
    is_paused: false,
    ctrl_c_copies: true,
    recording_hotkey: false,
    captured_hotkey: None,
});

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn key_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn ctrl_held() -> bool {
    key_down(VK_CONTROL) || key_down(VK_LCONTROL) || key_down(VK_RCONTROL)
}

fn alt_held() -> bool {
    key_down(VK_MENU) || key_down(VK_LMENU) || key_down(VK_RMENU)
}

fn shift_held() -> bool {
    key_down(VK_SHIFT) || key_down(VK_LSHIFT) || key_down(VK_RSHIFT)
}

fn is_modifier_vk(vk: u16) -> bool {
    matches!(
        vk,
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU | VK_SHIFT | VK_LSHIFT | VK_RSHIFT
    )
}

fn is_hotkey_trigger(hk: CustomHotkey, vk: u16) -> bool {
    if vk != hk.vk {
        return false;
    }
    if !hk.ctrl && !hk.alt && !hk.shift && is_modifier_vk(hk.vk) {
        return true;
    }
    ctrl_held() == hk.ctrl && alt_held() == hk.alt && shift_held() == hk.shift
}

fn is_hotkey_part(hk: CustomHotkey, vk: u16) -> bool {
    if vk == hk.vk {
        return true;
    }
    if hk.ctrl && matches!(vk, VK_CONTROL | VK_LCONTROL | VK_RCONTROL) {
        return true;
    }
    if hk.alt && matches!(vk, VK_MENU | VK_LMENU | VK_RMENU) {
        return true;
    }
    if hk.shift && matches!(vk, VK_SHIFT | VK_LSHIFT | VK_RSHIFT) {
        return true;
    }
    false
}

unsafe extern "system" fn keyboard_hook_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 {
        let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let vk = kb.vkCode as u16;
        if kb.dwExtraInfo == paste::ZOR_INJECT_TAG
            || ((kb.flags & 0x10) != 0 && !matches!(vk, 0xA6..=0xB7 | 0x7C..=0x87))
        {
            return unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) };
        }
        let msg = wparam as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        let mut swallow = false;
        let mut post_msg: Option<(isize, u32, usize)> = None;

        if let Ok(mut shared) = HOOK_SHARED.try_lock() {
            if shared.recording_hotkey {
                if is_down {
                    if vk == VK_ESCAPE {
                        shared.recording_hotkey = false;
                        shared.captured_hotkey = None;
                        post_msg = Some((shared.main_hwnd, WM_HOTKEY_RECORDED, 0));
                        swallow = true;
                    } else if !matches!(
                        vk,
                        VK_LCONTROL | VK_LMENU | VK_LSHIFT | VK_CONTROL | VK_MENU | VK_SHIFT
                    ) {
                        let is_standalone_right_mod = matches!(vk, VK_RMENU | VK_RCONTROL | VK_RSHIFT);
                        let hk = if is_standalone_right_mod {
                            CustomHotkey {
                                ctrl: false,
                                alt: false,
                                shift: false,
                                vk,
                            }
                        } else {
                            CustomHotkey {
                                ctrl: ctrl_held(),
                                alt: alt_held(),
                                shift: shift_held(),
                                vk,
                            }
                        };
                        shared.recording_hotkey = false;
                        shared.captured_hotkey = Some(hk);
                        post_msg = Some((shared.main_hwnd, WM_HOTKEY_RECORDED, 0));
                        swallow = true;
                    }
                }
            } else if is_down && vk == 0x43 /* 'C' */ && ctrl_held() && !alt_held() && !shift_held() && shared.ctrl_c_copies && (shared.is_recording || shared.is_paused) {
                let fg = unsafe { GetForegroundWindow() } as isize;
                // Only intercept Ctrl+C when user is NOT actively editing inside the overlay EDIT box
                if fg != shared.overlay_hwnd {
                    post_msg = Some((shared.main_hwnd, WM_OVERLAY_COPY, 0));
                    swallow = true;
                }
            } else if is_down && vk == VK_ESCAPE && (shared.is_recording || shared.is_paused) {
                post_msg = Some((shared.main_hwnd, WM_HOTKEY_CANCEL, 0));
                swallow = true;
            } else if is_down && vk == VK_RETURN && shared.is_paused {
                let fg = unsafe { GetForegroundWindow() } as isize;
                if fg == shared.overlay_hwnd {
                    post_msg = Some((shared.main_hwnd, WM_OVERLAY_INSERT, 0));
                    swallow = true;
                }
            } else if is_down {
                let mut matched: Option<(CustomHotkey, usize)> = None;
                if is_hotkey_trigger(shared.hotkey, vk) {
                    matched = Some((shared.hotkey, 0));
                } else if let Some(shk) = shared.secondary_hotkey {
                    if is_hotkey_trigger(shk, vk) {
                        matched = Some((shk, 0));
                    }
                }
                if matched.is_none() {
                    for (idx, &thk) in shared.target_hotkeys.iter().enumerate() {
                        if is_hotkey_trigger(thk, vk) {
                            matched = Some((thk, idx + 1));
                            break;
                        }
                    }
                }
                if let Some((hk, wp)) = matched {
                    if !shared.combo_active {
                        shared.combo_active = true;
                        shared.active_combo_hotkey = Some(hk);
                        post_msg = Some((shared.main_hwnd, WM_HOTKEY_DOWN, wp));
                    }
                    swallow = true;
                }
            } else if is_up && shared.combo_active {
                let active_hk = shared.active_combo_hotkey.unwrap_or(shared.hotkey);
                if is_hotkey_part(active_hk, vk) {
                    shared.combo_active = false;
                    shared.active_combo_hotkey = None;
                    post_msg = Some((shared.main_hwnd, WM_HOTKEY_UP, 0));
                    if !is_modifier_vk(vk) {
                        swallow = true;
                    }
                }
            }
        }

        if let Some((hwnd_val, m, wp)) = post_msg {
            if hwnd_val != 0 {
                unsafe {
                    PostMessageW(hwnd_val as HWND, m, wp, 0);
                }
            }
        }

        if swallow {
            return 1;
        }
    }

    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn mouse_hook_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 {
        let msg = wparam as u32;
        if matches!(
            msg,
            WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP
        ) {
            let ms = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
            let (vk, is_down, is_up) = match msg {
                WM_MBUTTONDOWN => (0x04u16, true, false),
                WM_MBUTTONUP => (0x04u16, false, true),
                WM_XBUTTONDOWN | WM_XBUTTONUP => {
                    let xbtn = ((ms.mouseData >> 16) & 0xFFFF) as u16;
                    let v = match xbtn {
                        1 => 0x05u16,
                        2 => 0x06u16,
                        _ => 0u16,
                    };
                    (v, msg == WM_XBUTTONDOWN, msg == WM_XBUTTONUP)
                }
                _ => (0u16, false, false),
            };

            if vk != 0 {
                let mut swallow = false;
                let mut post_msg: Option<(isize, u32, usize)> = None;

                if let Ok(mut shared) = HOOK_SHARED.try_lock() {
                    if shared.recording_hotkey {
                        if is_down {
                            let hk = CustomHotkey {
                                ctrl: ctrl_held(),
                                alt: alt_held(),
                                shift: shift_held(),
                                vk,
                            };
                            shared.recording_hotkey = false;
                            shared.captured_hotkey = Some(hk);
                            post_msg = Some((shared.main_hwnd, WM_HOTKEY_RECORDED, 0));
                            swallow = true;
                        }
                    } else if is_down {
                        let mut matched: Option<(CustomHotkey, usize)> = None;
                        if is_hotkey_trigger(shared.hotkey, vk) {
                            matched = Some((shared.hotkey, 0));
                        } else if let Some(shk) = shared.secondary_hotkey {
                            if is_hotkey_trigger(shk, vk) {
                                matched = Some((shk, 0));
                            }
                        }
                        if matched.is_none() {
                            for (idx, &thk) in shared.target_hotkeys.iter().enumerate() {
                                if is_hotkey_trigger(thk, vk) {
                                    matched = Some((thk, idx + 1));
                                    break;
                                }
                            }
                        }
                        if let Some((hk, wp)) = matched {
                            if !shared.combo_active {
                                shared.combo_active = true;
                                shared.active_combo_hotkey = Some(hk);
                                post_msg = Some((shared.main_hwnd, WM_HOTKEY_DOWN, wp));
                            }
                            swallow = true;
                        }
                    } else if is_up && shared.combo_active {
                        let active_hk = shared.active_combo_hotkey.unwrap_or(shared.hotkey);
                        if is_hotkey_part(active_hk, vk) {
                            shared.combo_active = false;
                            shared.active_combo_hotkey = None;
                            post_msg = Some((shared.main_hwnd, WM_HOTKEY_UP, 0));
                            swallow = true;
                        }
                    }
                }

                if let Some((hwnd_val, m, wp)) = post_msg {
                    if hwnd_val != 0 {
                        unsafe {
                            PostMessageW(hwnd_val as HWND, m, wp, 0);
                        }
                    }
                }

                if swallow {
                    return 1;
                }
            }
        }
    }

    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

fn spawn_update_check(main_hwnd: HWND) {
    let upd_hwnd = main_hwnd as isize;
    thread::spawn(move || {
        if let Some(info) = system::check_for_update() {
            if let Ok(mut g) = PENDING_UPDATE.lock() {
                *g = Some(info);
            }
            unsafe {
                PostMessageW(upd_hwnd as HWND, WM_UPDATE_FOUND, 0, 0);
            }
        }
    });
}

fn maybe_check_updates(app: &mut AppState) {
    if app.available_update.is_none()
        && !app.auto_update_started
        && app.last_update_check.elapsed().as_secs() >= 300
    {
        app.last_update_check = std::time::Instant::now();
        spawn_update_check(app.main_hwnd);
    }
}

fn create_zor_icon(accent_rgb: (u8, u8, u8), size: usize) -> HICON {
    let w = size;
    let h = size;
    let mut color = vec![0u8; w * h * 4];
    let mut mask = vec![0u8; (w / 8) * h];

    let (ar, ag, ab) = accent_rgb;
    let scale = size as f32 / 32.0;
    let half = (size as f32 - 1.0) * 0.5;
    let box_half = 15.0f32;
    let corner_r = 7.5f32;

    let arc_sdf = |px_abs: f32, py_abs: f32, cx: f32, r: f32, max_angle: f32, thick: f32| -> f32 {
        let dx = px_abs + cx;
        let angle = py_abs.atan2(dx);
        let d = if angle <= max_angle {
            (dx.hypot(py_abs) - r).abs()
        } else {
            let ex = r * max_angle.cos() - cx;
            let ey = r * max_angle.sin();
            (px_abs - ex).hypot(py_abs - ey)
        };
        d - thick
    };

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let px = (x as f32 - half) / scale;
            let py = (y as f32 - half) / scale;

            let qx = px.abs() - (box_half - corner_r);
            let qy = py.abs() - (box_half - corner_r);
            let sd_bg = (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)) - corner_r;

            let bg_alpha = (0.5 - sd_bg * scale).clamp(0.0, 1.0);
            if bg_alpha <= 0.02 {
                let byte_idx = y * (w / 8) + (x / 8);
                let bit = 7 - (x % 8);
                mask[byte_idx] |= 1 << bit;
                continue;
            }

            let sd_bar = px.abs().hypot((py.abs() - 8.5).max(0.0)) - 1.35;
            let sd_serif = ((px.abs() - 2.6).max(0.0)).hypot((py.abs() - 8.8).abs()) - 1.2;
            let sd_cursor = sd_bar.min(sd_serif);

            let sd_w1 = arc_sdf(px.abs(), py.abs(), 3.2, 9.2, 0.68, 1.1);
            let sd_w2 = arc_sdf(px.abs(), py.abs(), 2.0, 12.2, 0.69, 0.95);

            let cursor_cov = (0.5 - sd_cursor * scale).clamp(0.0, 1.0);
            let w1_cov = (0.5 - sd_w1 * scale).clamp(0.0, 1.0) * 0.90;
            let w2_cov = (0.5 - sd_w2 * scale).clamp(0.0, 1.0) * 0.65;
            let fg_cov = cursor_cov.max(w1_cov).max(w2_cov);

            let grad = 1.0 - ((y as f32 / h as f32) * 0.28);
            let br = (ar as f32 * grad).clamp(0.0, 255.0);
            let bg = (ag as f32 * grad).clamp(0.0, 255.0);
            let bb = (ab as f32 * grad).clamp(0.0, 255.0);

            let fr = br * (1.0 - fg_cov) + 255.0 * fg_cov;
            let fg = bg * (1.0 - fg_cov) + 255.0 * fg_cov;
            let fb = bb * (1.0 - fg_cov) + 255.0 * fg_cov;

            color[idx] = fb.round() as u8;
            color[idx + 1] = fg.round() as u8;
            color[idx + 2] = fr.round() as u8;
            color[idx + 3] = (bg_alpha * 255.0).round() as u8;
        }
    }

    unsafe {
        CreateIcon(
            ptr::null_mut(),
            w as i32,
            h as i32,
            1,
            32,
            mask.as_ptr(),
            color.as_ptr(),
        )
    }
}

fn update_tray_icon(hwnd: HWND, icon: HICON, tooltip: &str) {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_TIP;
    nid.hIcon = icon;
    let wide = to_wide(tooltip);
    let len = wide.len().min(nid.szTip.len() - 1);
    nid.szTip[..len].copy_from_slice(&wide[..len]);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn add_tray_icon(hwnd: HWND, icon: HICON, tooltip: &str) {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon;

    let wide = to_wide(tooltip);
    let len = wide.len().min(nid.szTip.len() - 1);
    nid.szTip[..len].copy_from_slice(&wide[..len]);

    unsafe {
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_short_tray_menu(hwnd: HWND, ui_lang: UiLanguage) -> usize {
    let tr = i18n::tr(ui_lang);
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        let add = |flags: u32, id: usize, label: &str| {
            let w = to_wide(label);
            AppendMenuW(menu, flags, id, w.as_ptr());
        };

        add(MF_STRING | MF_GRAYED, 0, "ZOR");
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        add(MF_STRING, CMD_OPEN_SETTINGS, tr.tray_settings);
        add(MF_STRING, CMD_OPEN_HISTORY, tr.tray_history);
        add(MF_STRING, CMD_RESET_OVERLAY, tr.tray_reset);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        add(MF_STRING, CMD_EXIT, tr.tray_exit);

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        ) as usize;
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(menu);
        cmd
    }
}

fn sync_hook_flags(is_recording: bool, is_paused: bool) {
    if let Ok(mut shared) = HOOK_SHARED.lock() {
        shared.is_recording = is_recording;
        shared.is_paused = is_paused;
    }
}

fn sync_hook_config(cfg: &AppConfig) {
    if let Ok(mut shared) = HOOK_SHARED.lock() {
        shared.hotkey = cfg.custom_hotkey;
        shared.secondary_hotkey = cfg.secondary_hotkey;
        shared.target_hotkeys = cfg.app_targets.iter().map(|t| t.hotkey).collect();
        shared.ctrl_c_copies = cfg.ctrl_c_copies;
        shared.combo_active = false;
        shared.active_combo_hotkey = None;
    }
}

fn start_recording(
    app: &mut AppState,
    keep_existing_draft: bool,
    target_binding: Option<AppTargetBinding>,
) {
    if app.recording.is_some() {
        return;
    }

    app.voice_send_triggered = false;

    if keep_existing_draft {
        if app.overlay.is_paused() {
            let edited = app.overlay.read_edit_text();
            app.draft_prefix = edited.trim().to_string();
        }
    } else {
        app.draft_prefix.clear();
        let fg = unsafe { GetForegroundWindow() } as isize;
        let is_own = fg == 0
            || fg == app.overlay.hwnd as isize
            || fg == app.main_hwnd as isize
            || fg == app.settings.hwnd as isize;

        if let Some(binding) = target_binding {
            app.return_hwnd = if fg != 0
                && fg != app.overlay.hwnd as isize
                && fg != app.main_hwnd as isize
            {
                Some(fg)
            } else {
                Some(0)
            };
            if let Some(found_hwnd) = paste::find_window_by_process(&binding.process_name) {
                app.target_hwnd = found_hwnd;
            } else if !is_own {
                app.target_hwnd = fg;
            }
            app.active_binding = Some(binding);
        } else {
            app.active_binding = None;
            app.return_hwnd = None;
            if !is_own {
                app.target_hwnd = fg;
            }
        }
    }

    let (audio_tx, audio_rx) = mpsc::channel::<AudioChunk>();
    let mic = match MicRecorder::start(audio_tx) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Mic error: {e}");
            return;
        }
    };

    app.session_id = app.session_id.wrapping_add(1);
    let sid = app.session_id;
    let stop_action = Arc::new(AtomicU8::new(STOP_INSERT));
    let stop_action_clone = Arc::clone(&stop_action);
    app.pending_stop_action = Some(Arc::clone(&stop_action));
    let engine = Arc::clone(&app.engine);
    let lang_mode = app.config.language;
    let punct_mode = app.config.punctuation;
    let auto_cap = app.config.auto_capitalize;
    let voice_kw = if app.config.voice_send_enabled && !app.config.voice_send_words.trim().is_empty() {
        Some(app.config.voice_send_words.clone())
    } else {
        None
    };
    let worker_tx = app.worker_tx.clone();
    let main_hwnd_val = app.main_hwnd as isize;

    thread::spawn(move || {
        let tx_live = worker_tx.clone();
        let res = run_live_session(
            &engine,
            lang_mode,
            punct_mode,
            auto_cap,
            voice_kw.as_deref(),
            audio_rx,
            move |update| {
                let _ = tx_live.send(WorkerMsg::Live { sid, update });
                unsafe {
                    PostMessageW(main_hwnd_val as HWND, WM_ASR_EVENT, 0, 0);
                }
            },
        );

        let action = stop_action_clone.load(Ordering::SeqCst);
        let _ = worker_tx.send(WorkerMsg::Finished { sid, res, action });
        unsafe {
            PostMessageW(main_hwnd_val as HWND, WM_ASR_EVENT, 0, 0);
        }
    });

    app.recording = Some(ActiveRecording {
        _mic: mic,
        stop_action,
    });

    sync_hook_flags(true, false);

    app.overlay.show_recording(
        app.target_hwnd,
        app.config.language.badge(),
        app.draft_prefix.clone(),
    );
    unsafe {
        SetTimer(app.main_hwnd, TIMER_PULSE_ID, 80, None);
    }
}

fn stop_recording(app: &mut AppState, action: u8) {
    if let Some(rec) = app.recording.take() {
        rec.stop_action.store(action, Ordering::SeqCst);
        if action == STOP_CANCEL {
            app.draft_prefix.clear();
            app.active_binding = None;
            app.return_hwnd = None;
            app.overlay.hide();
            unsafe {
                KillTimer(app.main_hwnd, TIMER_PULSE_ID);
            }
            sync_hook_flags(false, false);
        } else {
            if action == STOP_INSERT {
                app.overlay.set_finalizing();
            }
            sync_hook_flags(false, action == STOP_PAUSE);
        }
        drop(rec);
    } else if action == STOP_CANCEL {
        if let Some(pending) = app.pending_stop_action.as_ref() {
            pending.store(STOP_CANCEL, Ordering::SeqCst);
        }
        app.draft_prefix.clear();
        app.active_binding = None;
        app.return_hwnd = None;
        app.overlay.hide();
        unsafe {
            KillTimer(app.main_hwnd, TIMER_PULSE_ID);
        }
        sync_hook_flags(false, false);
    }
}

fn combine_with_prefix(prefix: &str, new_text: &str) -> String {
    match (prefix.trim(), new_text.trim()) {
        ("", "") => String::new(),
        (p, "") => p.to_string(),
        ("", n) => n.to_string(),
        (p, n) => format!("{p} {n}"),
    }
}

fn record_history(app: &mut AppState, lang: &str, text: &str) {
    if app.config.save_history && !text.trim().is_empty() {
        app.history.push(lang, text, app.config.history_limit);
        app.settings.sync_data(&app.config, &app.history);
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            let event = (lparam & 0xFFFF) as u32;
            if event == WM_LBUTTONUP {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        app.settings
                            .open(SettingsTab::Overview, &app.config, &app.history);
                        maybe_check_updates(app);
                    }
                });
            } else if event == WM_RBUTTONUP {
                let ui_lang = APP.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .map(|a| a.config.ui_language)
                        .unwrap_or(UiLanguage::Ru)
                });
                let cmd = show_short_tray_menu(hwnd, ui_lang);
                match cmd {
                    CMD_OPEN_SETTINGS => {
                        APP.with(|cell| {
                            if let Some(app) = cell.borrow_mut().as_mut() {
                                app.settings
                                    .open(SettingsTab::Overview, &app.config, &app.history);
                                maybe_check_updates(app);
                            }
                        });
                    }
                    CMD_OPEN_HISTORY => {
                        APP.with(|cell| {
                            if let Some(app) = cell.borrow_mut().as_mut() {
                                app.settings
                                    .open(SettingsTab::History, &app.config, &app.history);
                                maybe_check_updates(app);
                            }
                        });
                    }
                    CMD_RESET_OVERLAY => {
                        APP.with(|cell| {
                            if let Some(app) = cell.borrow_mut().as_mut() {
                                app.overlay.reset_geometry();
                                app.config.overlay_geom = app.overlay.geometry();
                                app.config.save();
                                app.settings.sync_data(&app.config, &app.history);
                            }
                        });
                    }
                    CMD_EXIT => {
                        APP.with(|cell| {
                            if let Some(app) = cell.borrow_mut().as_mut() {
                                stop_recording(app, STOP_CANCEL);
                                remove_tray_icon(hwnd);
                                unsafe {
                                    PostQuitMessage(0);
                                }
                            }
                        });
                    }
                    _ => {}
                }
            }
            0
        }
        WM_BRING_TO_FRONT => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow().as_ref() {
                    app.settings
                        .open(SettingsTab::Overview, &app.config, &app.history);
                }
            });
            0
        }
        WM_UPDATE_FOUND => {
            let found = PENDING_UPDATE.lock().ok().and_then(|mut g| g.take());
            if let Some(info) = found {
                let start_idle_timer = APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        app.settings.set_update_available(Some(info.version.clone()));
                        app.available_update = Some(info);
                        app.config.auto_update && !app.auto_update_started
                    } else {
                        false
                    }
                });
                if start_idle_timer {
                    unsafe {
                        SetTimer(hwnd, TIMER_IDLE_UPDATE_ID, 15_000, None);
                    }
                }
            }
            0
        }
        WM_SETTINGS_START_UPDATE => {
            let info_opt = APP.with(|cell| {
                let mut guard = cell.borrow_mut();
                let app = guard.as_mut()?;
                if app.auto_update_started {
                    return None;
                }
                let info = app.available_update.clone()?;
                app.auto_update_started = true;
                Some(info)
            });
            if let Some(info) = info_opt {
                unsafe {
                    KillTimer(hwnd, TIMER_IDLE_UPDATE_ID);
                }
                let main_hwnd_val = hwnd as isize;
                thread::spawn(move || {
                    match system::download_and_launch_updater(&info) {
                        Ok(()) => unsafe {
                            PostMessageW(main_hwnd_val as HWND, WM_UPDATE_READY_EXIT, 0, 0);
                        },
                        Err(_) => unsafe {
                            PostMessageW(main_hwnd_val as HWND, WM_UPDATE_FAILED, 0, 0);
                        },
                    }
                });
            }
            0
        }
        WM_UPDATE_READY_EXIT => {
            unsafe {
                remove_tray_icon(hwnd);
                PostQuitMessage(0);
            }
            0
        }
        WM_UPDATE_FAILED => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.auto_update_started = false;
                    app.settings.set_updating(false);
                }
            });
            0
        }
        WM_OVERLAY_OPEN_SETTINGS => {
            let tab = match wparam {
                1 => SettingsTab::Panel,
                2 => SettingsTab::History,
                _ => SettingsTab::Overview,
            };
            APP.with(|cell| {
                if let Some(app) = cell.borrow().as_ref() {
                    app.settings.open(tab, &app.config, &app.history);
                }
            });
            0
        }
        WM_SETTINGS_RECORD_HOTKEY => {
            if let Ok(mut shared) = HOOK_SHARED.lock() {
                shared.recording_hotkey = true;
                shared.captured_hotkey = None;
            }
            0
        }
        WM_HOTKEY_RECORDED => {
            let captured = HOOK_SHARED
                .lock()
                .ok()
                .and_then(|mut s| s.captured_hotkey.take());
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if let Some(hk) = captured {
                        if let Some(idx) = app.settings.recording_target_index() {
                            if let Some(t) = app.config.app_targets.get_mut(idx) {
                                t.hotkey = hk;
                            }
                        } else if app.settings.is_recording_secondary() {
                            app.config.secondary_hotkey = Some(hk);
                        } else {
                            app.config.custom_hotkey = hk;
                        }
                        app.config.save();
                        sync_hook_config(&app.config);
                        app.settings.sync_data(&app.config, &app.history);
                        app.settings
                            .notify_toast(i18n::tr(app.config.ui_language).toast_hotkey_saved);
                    } else {
                        app.settings.set_recording_hotkey(false);
                    }
                }
            });
            0
        }
        WM_SETTINGS_CONFIG_CHANGED => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    let new_cfg = app.settings.take_config();
                    let geom_changed = new_cfg.overlay_geom != app.config.overlay_geom;
                    let lang_changed = new_cfg.language != app.config.language;
                    let updates_changed = new_cfg.auto_update != app.config.auto_update;
                    let appearance_changed = new_cfg.ui_language != app.config.ui_language
                        || new_cfg.theme != app.config.theme
                        || new_cfg.accent != app.config.accent
                        || new_cfg.overlay_look != app.config.overlay_look
                        || new_cfg.show_copy_btn != app.config.show_copy_btn;
                    app.config = new_cfg;
                    app.history.apply_limit(app.config.history_limit);
                    app.config.save();
                    sync_hook_config(&app.config);
                    if updates_changed {
                        unsafe {
                            if app.config.auto_update
                                && app.available_update.is_some()
                                && !app.auto_update_started
                            {
                                SetTimer(app.main_hwnd, TIMER_IDLE_UPDATE_ID, 15_000, None);
                            } else if !app.config.auto_update {
                                KillTimer(app.main_hwnd, TIMER_IDLE_UPDATE_ID);
                            }
                        }
                    }
                    if appearance_changed {
                        app.overlay.set_appearance(
                            app.config.ui_language,
                            app.config.theme,
                            app.config.accent,
                            app.config.overlay_look,
                            app.config.show_copy_btn,
                        );
                        let accent_rgb = theme::accent_rgb(app.config.accent);
                        let new_icon = create_zor_icon(accent_rgb, 32);
                        let new_big = create_zor_icon(accent_rgb, 256);
                        let tip = format!(
                            "ZOR ({}) | {}",
                            app.config.custom_hotkey.label(),
                            i18n::tr(app.config.ui_language).tray_tooltip_hint
                        );
                        update_tray_icon(app.main_hwnd, new_icon, &tip);
                        app.settings.set_icons(new_icon, new_big);
                        let old = app.tray_icon;
                        let old_big = app.big_icon;
                        app.tray_icon = new_icon;
                        app.big_icon = new_big;
                        unsafe {
                            DestroyIcon(old);
                            DestroyIcon(old_big);
                        }
                    }
                    if geom_changed {
                        app.overlay.apply_geometry(app.config.overlay_geom);
                    }
                    if lang_changed {
                        app.overlay.update_lang_badge(app.config.language.badge());
                        if app.recording.is_some() {
                            stop_recording(app, STOP_SWITCH_LANG);
                        }
                    }
                }
            });
            0
        }
        WM_SETTINGS_HISTORY_CLEAR => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.history = HistoryStore::load();
                    app.settings.sync_data(&app.config, &app.history);
                }
            });
            0
        }
        WM_SETTINGS_HISTORY_COPY => {
            let text = APP.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .map(|app| app.settings.take_pending_history_text())
                    .unwrap_or_default()
            });
            if !text.is_empty() {
                paste::copy_to_clipboard(&text);
            }
            0
        }
        WM_HOTKEY_DOWN => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    let binding = if wparam > 0 {
                        app.config.app_targets.get(wparam - 1).cloned()
                    } else {
                        None
                    };
                    if app.overlay.is_paused() {
                        start_recording(app, true, binding);
                        return;
                    }
                    match app.config.mode {
                        ActivationMode::PushToTalk => start_recording(app, false, binding),
                        ActivationMode::Toggle => {
                            if app.recording.is_some() {
                                let act = if app.config.confirm_before_paste {
                                    STOP_PAUSE
                                } else {
                                    STOP_INSERT
                                };
                                stop_recording(app, act);
                            } else {
                                start_recording(app, false, binding);
                            }
                        }
                    }
                }
            });
            0
        }
        WM_HOTKEY_UP => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if app.config.mode == ActivationMode::PushToTalk && app.recording.is_some() {
                        let act = if app.config.confirm_before_paste {
                            STOP_PAUSE
                        } else {
                            STOP_INSERT
                        };
                        stop_recording(app, act);
                    }
                }
            });
            0
        }
        WM_HOTKEY_CANCEL | WM_OVERLAY_CANCEL => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    stop_recording(app, STOP_CANCEL);
                }
            });
            0
        }
        WM_OVERLAY_CYCLE_LANG => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.config.language = app.config.language.next();
                    app.config.save();
                    app.overlay.update_lang_badge(app.config.language.badge());
                    app.settings.sync_data(&app.config, &app.history);
                    if app.recording.is_some() {
                        stop_recording(app, STOP_SWITCH_LANG);
                    }
                }
            });
            0
        }
        WM_OVERLAY_PAUSE_RESUME => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if app.recording.is_some() {
                        stop_recording(app, STOP_PAUSE);
                    } else if app.overlay.is_paused() {
                        start_recording(app, true, None);
                    }
                }
            });
            0
        }
        WM_OVERLAY_GEOM_CHANGED => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.config.overlay_geom = app.overlay.geometry();
                    app.config.save();
                    app.settings.sync_data(&app.config, &app.history);
                }
            });
            0
        }
        WM_OVERLAY_COPY => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    let text = if app.overlay.is_paused() {
                        app.overlay.read_edit_text()
                    } else {
                        app.overlay.current_text()
                    };
                    if !text.trim().is_empty() {
                        let lang = app.last_detected_lang.clone();
                        paste::copy_to_clipboard(&text);
                        record_history(app, &lang, &text);
                        stop_recording(app, STOP_CANCEL);
                    }
                }
            });
            0
        }
        WM_OVERLAY_INSERT => {
            let mut to_paste: Option<(isize, String, PasteMethod, bool, Option<isize>)> = None;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if app.recording.is_some() {
                        stop_recording(app, STOP_INSERT);
                    } else if app.overlay.is_paused() {
                        let text = app.overlay.read_edit_text();
                        let lang = app.last_detected_lang.clone();
                        let binding = app.active_binding.take();
                        let ret_hwnd = app.return_hwnd.take();
                        app.draft_prefix.clear();
                        app.overlay.hide();
                        sync_hook_flags(false, false);
                        if !text.trim().is_empty() {
                            record_history(app, &lang, &text);
                            let press_enter = binding.as_ref().map_or(false, |b| b.press_enter);
                            let return_to = if binding.as_ref().map_or(false, |b| b.return_focus) {
                                ret_hwnd
                            } else {
                                None
                            };
                            to_paste = Some((
                                app.target_hwnd,
                                text,
                                app.config.paste_method,
                                press_enter,
                                return_to,
                            ));
                        }
                    }
                }
            });
            if let Some((target, text, method, press_enter, return_to)) = to_paste {
                thread::spawn(move || {
                    paste::insert_text_ex(target, &text, method, press_enter, return_to);
                });
            }
            0
        }
        WM_ASR_EVENT => {
            let mut to_paste: Option<(isize, String, PasteMethod, bool, Option<isize>)> = None;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    while let Ok(ev) = app.worker_rx.try_recv() {
                        match ev {
                            WorkerMsg::Live { sid, update: u } => {
                                if sid == app.session_id && app.recording.is_some() {
                                    app.last_detected_lang = u.lang_badge.clone();
                                    app.overlay.update_live(
                                        u.committed,
                                        u.partial,
                                        u.lang_badge,
                                        u.rms,
                                    );
                                    if u.voice_send_triggered {
                                        app.voice_send_triggered = true;
                                        stop_recording(app, STOP_INSERT);
                                    }
                                }
                            }
                            WorkerMsg::Finished { sid, res, action } => {
                                if sid != app.session_id {
                                    continue;
                                }
                                app.pending_stop_action = None;
                                unsafe {
                                    KillTimer(app.main_hwnd, TIMER_PULSE_ID);
                                }
                                let combined = combine_with_prefix(&app.draft_prefix, &res.text);
                                app.last_detected_lang = res.lang.clone();
                                match action {
                                    STOP_CANCEL => {
                                        app.draft_prefix.clear();
                                        app.active_binding = None;
                                        app.return_hwnd = None;
                                        app.overlay.hide();
                                        sync_hook_flags(false, false);
                                    }
                                    STOP_PAUSE => {
                                        app.draft_prefix = combined.clone();
                                        app.overlay.show_paused(
                                            &combined,
                                            app.config.language.badge(),
                                            true,
                                        );
                                        sync_hook_flags(false, true);
                                    }
                                    STOP_SWITCH_LANG => {
                                        app.draft_prefix = combined;
                                        start_recording(app, true, None);
                                    }
                                    _ => {
                                        let binding = app.active_binding.take();
                                        let ret_hwnd = app.return_hwnd.take();
                                        let via_voice = app.voice_send_triggered;
                                        app.voice_send_triggered = false;
                                        app.draft_prefix.clear();
                                        app.overlay.hide();
                                        sync_hook_flags(false, false);
                                        if !combined.is_empty() {
                                            record_history(app, &res.lang, &combined);
                                            let press_enter = binding
                                                .as_ref()
                                                .map_or(false, |b| b.press_enter)
                                                || (via_voice && app.config.voice_send_enter);
                                            let return_to = if binding
                                                .as_ref()
                                                .map_or(false, |b| b.return_focus)
                                            {
                                                ret_hwnd
                                            } else {
                                                None
                                            };
                                            to_paste = Some((
                                                app.target_hwnd,
                                                combined,
                                                app.config.paste_method,
                                                press_enter,
                                                return_to,
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            });
            if let Some((target, text, method, press_enter, return_to)) = to_paste {
                thread::spawn(move || {
                    paste::insert_text_ex(target, &text, method, press_enter, return_to);
                });
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_PULSE_ID {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        app.overlay.pulse_tick();
                    }
                });
            } else if wparam == TIMER_IDLE_UPDATE_ID {
                let info_to_install = APP.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let app = guard.as_mut()?;
                    if !app.config.auto_update
                        || app.auto_update_started
                        || app.recording.is_some()
                        || app.overlay.is_paused()
                        || app.settings.is_visible()
                        || system::idle_seconds() < 60
                    {
                        return None;
                    }
                    let info = app.available_update.clone()?;
                    app.auto_update_started = true;
                    app.settings.set_updating(true);
                    Some(info)
                });
                if let Some(info) = info_to_install {
                    unsafe {
                        KillTimer(hwnd, TIMER_IDLE_UPDATE_ID);
                    }
                    let main_hwnd_val = hwnd as isize;
                    thread::spawn(move || {
                        match system::download_and_launch_updater(&info) {
                            Ok(()) => unsafe {
                                PostMessageW(main_hwnd_val as HWND, WM_UPDATE_READY_EXIT, 0, 0);
                            },
                            Err(_) => unsafe {
                                PostMessageW(main_hwnd_val as HWND, WM_UPDATE_FAILED, 0, 0);
                            },
                        }
                    });
                }
            } else if wparam == TIMER_UPDATE_CHECK_ID {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        maybe_check_updates(app);
                    }
                });
            }
            0
        }
        WM_DESTROY => {
            remove_tray_icon(hwnd);
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn show_error_box(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let text = to_wide(msg);
    let title = to_wide("ZOR: Ошибка");
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let _single_instance = match system::SingleInstanceGuard::acquire() {
        Some(g) => g,
        None => {
            let existing = unsafe { FindWindowW(to_wide("ZorMainClass").as_ptr(), ptr::null()) };
            if !existing.is_null() {
                unsafe {
                    PostMessageW(existing, WM_BRING_TO_FRONT, 0, 0);
                }
            }
            let cfg = AppConfig::load();
            let msg = if cfg.ui_language == UiLanguage::Ru {
                "ZOR уже запущен (проверьте иконку в трее)."
            } else {
                "ZOR is already running (check the system tray)."
            };
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    ptr::null_mut(),
                    to_wide(msg).as_ptr(),
                    to_wide("ZOR").as_ptr(),
                    0x0000_0040, // MB_OK | MB_ICONINFORMATION
                );
            }
            return;
        }
    };

    let engine = match AsrEngine::load() {
        Ok(e) => e,
        Err(e) => {
            show_error_box(&e);
            return;
        }
    };

    let is_first_run = !AppConfig::path().exists();
    let config = AppConfig::load();
    let history = HistoryStore::load();

    let main_hwnd = unsafe {
        let hinstance = GetModuleHandleW(ptr::null());
        let class_name = to_wide("ZorMainClass");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(main_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: ptr::null_mut(),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        CreateWindowExW(
            0,
            class_name.as_ptr(),
            to_wide("ZOR").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };

    if main_hwnd.is_null() {
        show_error_box("Не удалось создать главное окно");
        return;
    }

    let init_accent_rgb = theme::accent_rgb(config.accent);
    let tray_icon = create_zor_icon(init_accent_rgb, 32);
    let big_icon = create_zor_icon(init_accent_rgb, 256);

    let overlay = match OverlayWindow::create(
        main_hwnd,
        config.overlay_geom,
        config.ui_language,
        config.theme,
        config.accent,
        config.overlay_look,
        config.show_copy_btn,
    ) {
        Ok(o) => o,
        Err(e) => {
            show_error_box(&e);
            return;
        }
    };

    let settings = match SettingsWindow::create(main_hwnd, config.clone(), history.clone(), tray_icon, big_icon) {
        Ok(s) => s,
        Err(e) => {
            show_error_box(&e);
            return;
        }
    };

    if let Ok(mut shared) = HOOK_SHARED.lock() {
        shared.main_hwnd = main_hwnd as isize;
        shared.overlay_hwnd = overlay.hwnd as isize;
        shared.hotkey = config.custom_hotkey;
        shared.secondary_hotkey = config.secondary_hotkey;
        shared.target_hotkeys = config.app_targets.iter().map(|t| t.hotkey).collect();
        shared.combo_active = false;
        shared.active_combo_hotkey = None;
        shared.is_recording = false;
        shared.is_paused = false;
        shared.ctrl_c_copies = config.ctrl_c_copies;
        shared.recording_hotkey = false;
        shared.captured_hotkey = None;
    }

    add_tray_icon(
        main_hwnd,
        tray_icon,
        &format!(
            "ZOR ({}) | {}",
            config.custom_hotkey.label(),
            i18n::tr(config.ui_language).tray_tooltip_hint
        ),
    );

    let (worker_tx, worker_rx) = mpsc::channel::<WorkerMsg>();

    APP.with(|cell| {
        *cell.borrow_mut() = Some(AppState {
            main_hwnd,
            overlay,
            settings,
            config,
            history,
            engine,
            recording: None,
            session_id: 0,
            pending_stop_action: None,
            target_hwnd: 0,
            return_hwnd: None,
            active_binding: None,
            voice_send_triggered: false,
            draft_prefix: String::new(),
            last_detected_lang: "RU".to_string(),
            worker_tx,
            worker_rx,
            available_update: None,
            auto_update_started: false,
            last_update_check: std::time::Instant::now(),
            tray_icon,
            big_icon,
        });
    });

    if is_first_run {
        APP.with(|cell| {
            if let Some(app) = cell.borrow().as_ref() {
                app.config.save();
                app.settings.open(SettingsTab::Overview, &app.config, &app.history);
            }
        });
    }

    spawn_update_check(main_hwnd);
    unsafe {
        SetTimer(main_hwnd, TIMER_UPDATE_CHECK_ID, 30 * 60 * 1000, None);
    }

    let hook: HHOOK = unsafe {
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), ptr::null_mut(), 0)
    };
    let mouse_hook: HHOOK = unsafe {
        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), ptr::null_mut(), 0)
    };

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !hook.is_null() {
            UnhookWindowsHookEx(hook);
        }
        if !mouse_hook.is_null() {
            UnhookWindowsHookEx(mouse_hook);
        }
        APP.with(|cell| {
            if let Some(mut app) = cell.borrow_mut().take() {
                app.overlay.shutdown();
                app.settings.shutdown();
                DestroyIcon(app.tray_icon);
                DestroyIcon(app.big_icon);
            }
        });
    }
}
