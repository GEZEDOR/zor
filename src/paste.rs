use crate::config::PasteMethod;
use std::ptr;
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU,
    VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_SHIFT, VK_V,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_MINIMIZE, SW_RESTORE,
    SetForegroundWindow, ShowWindow,
};

const CF_UNICODETEXT: u32 = 13;
pub const ZOR_INJECT_TAG: usize = 0x5A4F_5201;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn make_key_input(vk: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if key_up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: ZOR_INJECT_TAG,
            },
        },
    }
}

fn make_unicode_input(code_unit: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: code_unit,
                dwFlags: KEYEVENTF_UNICODE | if key_up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: ZOR_INJECT_TAG,
            },
        },
    }
}

fn release_held_modifiers() {
    let mods = [
        VK_LCONTROL,
        VK_RCONTROL,
        VK_CONTROL,
        VK_LMENU,
        VK_RMENU,
        VK_MENU,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_SHIFT,
    ];
    let mut inputs = Vec::new();
    unsafe {
        for &vk in &mods {
            if (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 {
                inputs.push(make_key_input(vk, true));
            }
        }
        if !inputs.is_empty() {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
            thread::sleep(Duration::from_millis(15));
        }
    }
}

fn direct_type_text(text: &str) {
    release_held_modifiers();

    let mut inputs: Vec<INPUT> = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        if unit == b'\r' as u16 {
            continue;
        }
        if unit == b'\n' as u16 {
            inputs.push(make_key_input(VK_RETURN, false));
            inputs.push(make_key_input(VK_RETURN, true));
        } else {
            inputs.push(make_unicode_input(unit, false));
            inputs.push(make_unicode_input(unit, true));
        }
    }

    // Send in chunks of 64 events so target apps never drop long bursts
    for chunk in inputs.chunks(64) {
        unsafe {
            SendInput(
                chunk.len() as u32,
                chunk.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
        if inputs.len() > 64 {
            thread::sleep(Duration::from_millis(2));
        }
    }
}

fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(ptr::null_mut()) == 0 {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let result = if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                GlobalUnlock(handle);
                Some(s)
            } else {
                None
            }
        } else {
            None
        };
        CloseClipboard();
        result
    }
}

fn set_clipboard_dword_marker(format_name: &str, value: u32) {
    unsafe {
        let fmt = RegisterClipboardFormatW(to_wide(format_name).as_ptr());
        if fmt != 0 {
            let hmem = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of::<u32>());
            if !hmem.is_null() {
                let dst = GlobalLock(hmem) as *mut u32;
                if !dst.is_null() {
                    *dst = value;
                    GlobalUnlock(hmem);
                    SetClipboardData(fmt, hmem);
                }
            }
        }
    }
}

fn write_clipboard_text(text: &str, exclude_history: bool) -> bool {
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = utf16.len() * std::mem::size_of::<u16>();

    for _ in 0..5 {
        unsafe {
            if OpenClipboard(ptr::null_mut()) != 0 {
                EmptyClipboard();
                let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
                if !hmem.is_null() {
                    let dst = GlobalLock(hmem) as *mut u16;
                    if !dst.is_null() {
                        ptr::copy_nonoverlapping(utf16.as_ptr(), dst, utf16.len());
                        GlobalUnlock(hmem);
                        SetClipboardData(CF_UNICODETEXT, hmem);
                        if exclude_history {
                            // Standard Windows 10/11 markers to keep Win+V Clipboard History clean
                            set_clipboard_dword_marker("ExcludeClipboardContentFromMonitorProcessing", 1);
                            set_clipboard_dword_marker("CanIncludeInClipboardHistory", 0);
                            set_clipboard_dword_marker("CanUploadToCloudClipboard", 0);
                        }
                        CloseClipboard();
                        return true;
                    }
                }
                CloseClipboard();
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn clipboard_paste_text(text: &str) {
    let previous = read_clipboard_text();
    if !write_clipboard_text(text, true) {
        return;
    }

    release_held_modifiers();

    let inputs = [
        make_key_input(VK_CONTROL, false),
        make_key_input(VK_V, false),
        make_key_input(VK_V, true),
        make_key_input(VK_CONTROL, true),
    ];

    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }

    if let Some(prev) = previous {
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(180));
            write_clipboard_text(&prev, true);
        });
    }
}

pub fn copy_to_clipboard(text: &str) {
    let trimmed = text.trim();
    if !trimmed.is_empty() {
        let _ = write_clipboard_text(trimmed, false);
    }
}

#[derive(Clone, Debug)]
pub struct RunningWindow {
    pub title: String,
    pub process_name: String,
}

fn process_name_for_hwnd(hwnd: HWND) -> Option<String> {
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if hproc.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(hproc);
        if ok == 0 || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let name = full.rsplit(['\\', '/']).next().unwrap_or(&full).to_string();
        Some(name)
    }
}

pub fn list_open_windows() -> Vec<RunningWindow> {
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return 1;
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let title = String::from_utf16_lossy(&buf[..copied.max(0) as usize])
                .trim()
                .to_string();
            if title.is_empty() || title == "ZOR" || title == "ZOR Overlay" || title == "Program Manager" {
                return 1;
            }
            if let Some(proc_name) = process_name_for_hwnd(hwnd) {
                if proc_name.eq_ignore_ascii_case("zor.exe")
                    || proc_name.eq_ignore_ascii_case("explorer.exe")
                    || proc_name.eq_ignore_ascii_case("TextInputHost.exe")
                {
                    return 1;
                }
                let list = &mut *(lparam as *mut Vec<RunningWindow>);
                if !list.iter().any(|w| w.process_name.eq_ignore_ascii_case(&proc_name)) {
                    list.push(RunningWindow {
                        title,
                        process_name: proc_name,
                    });
                }
            }
        }
        1
    }

    let mut list: Vec<RunningWindow> = Vec::new();
    unsafe {
        EnumWindows(Some(enum_proc), &mut list as *mut _ as LPARAM);
    }
    list
}

pub fn find_window_by_process(process_name: &str) -> Option<isize> {
    struct Search<'a> {
        target: &'a str,
        found: Option<isize>,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return 1;
            }
            let st = &mut *(lparam as *mut Search<'_>);
            if let Some(pname) = process_name_for_hwnd(hwnd) {
                if pname.eq_ignore_ascii_case(st.target) {
                    st.found = Some(hwnd as isize);
                    return 0;
                }
            }
        }
        1
    }

    let mut st = Search {
        target: process_name,
        found: None,
    };
    unsafe {
        EnumWindows(Some(enum_proc), &mut st as *mut _ as LPARAM);
    }
    st.found
}

fn force_foreground(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
            thread::sleep(Duration::from_millis(55));
        }
        let fg = GetForegroundWindow();
        if fg == hwnd {
            return;
        }
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if !fg.is_null() {
            GetWindowThreadProcessId(fg, ptr::null_mut())
        } else {
            0
        };
        let target_tid = GetWindowThreadProcessId(hwnd, ptr::null_mut());

        if fg_tid != 0 && fg_tid != cur_tid {
            AttachThreadInput(cur_tid, fg_tid, 1);
        }
        if target_tid != 0 && target_tid != cur_tid && target_tid != fg_tid {
            AttachThreadInput(cur_tid, target_tid, 1);
        }

        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);

        if target_tid != 0 && target_tid != cur_tid && target_tid != fg_tid {
            AttachThreadInput(cur_tid, target_tid, 0);
        }
        if fg_tid != 0 && fg_tid != cur_tid {
            AttachThreadInput(cur_tid, fg_tid, 0);
        }
    }
}

pub fn insert_text_ex(
    target_hwnd: isize,
    text: &str,
    method: PasteMethod,
    press_enter: bool,
    return_hwnd: Option<isize>,
) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }

    let mut switched_to_target = false;
    if target_hwnd != 0 {
        let th = target_hwnd as HWND;
        let fg = unsafe { GetForegroundWindow() };
        if fg as isize != target_hwnd {
            switched_to_target = true;
            force_foreground(th);
            thread::sleep(Duration::from_millis(65));
        }
    }

    match method {
        PasteMethod::DirectType => direct_type_text(trimmed),
        PasteMethod::Clipboard => clipboard_paste_text(trimmed),
    }

    if press_enter {
        thread::sleep(Duration::from_millis(30));
        let enter_inputs = [
            make_key_input(VK_RETURN, false),
            make_key_input(VK_RETURN, true),
        ];
        unsafe {
            SendInput(
                enter_inputs.len() as u32,
                enter_inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }

    if let Some(ret) = return_hwnd {
        thread::sleep(Duration::from_millis(90));
        if switched_to_target && target_hwnd != 0 {
            unsafe {
                ShowWindow(target_hwnd as HWND, SW_MINIMIZE);
            }
        }
        if ret != 0 && ret != target_hwnd {
            force_foreground(ret as HWND);
        }
    }
}
