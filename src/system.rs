use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey,
    RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

#[repr(C)]
struct LastInputInfo {
    cb_size: u32,
    dw_time: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetLastInputInfo(plii: *mut LastInputInfo) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(
        lp_mutex_attributes: *const core::ffi::c_void,
        b_initial_owner: i32,
        lp_name: *const u16,
    ) -> HANDLE;
    fn GetTickCount() -> u32;
}

pub fn idle_seconds() -> u32 {
    let mut lii = LastInputInfo {
        cb_size: std::mem::size_of::<LastInputInfo>() as u32,
        dw_time: 0,
    };
    unsafe {
        if GetLastInputInfo(&mut lii) != 0 {
            GetTickCount().wrapping_sub(lii.dw_time) / 1000
        } else {
            0
        }
    }
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "ZOR";
const GITHUB_LATEST_URL: &str = "https://api.github.com/repos/GEZEDOR/zor/releases/latest";

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct SingleInstanceGuard {
    handle: HANDLE,
}

impl SingleInstanceGuard {
    pub fn acquire() -> Option<Self> {
        let name = to_wide("Local\\ZOR_VoiceDictation_SingleInstance");
        unsafe {
            let h = CreateMutexW(ptr::null(), 1, name.as_ptr());
            if h.is_null() {
                return Some(Self { handle: ptr::null_mut() });
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return None;
            }
            Some(Self { handle: h })
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide(RUN_KEY);
    let val_name = to_wide(RUN_VALUE_NAME);
    let mut hkey: HKEY = ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return false;
        }
        let mut size: u32 = 0;
        let ok = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut size,
        ) == 0
            && size > 2;
        RegCloseKey(hkey);
        ok
    }
}

pub fn set_autostart(enabled: bool) -> bool {
    let subkey = to_wide(RUN_KEY);
    let val_name = to_wide(RUN_VALUE_NAME);
    let mut hkey: HKEY = ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
            return false;
        }
        let ok = if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe.display());
                let wide = to_wide(&cmd);
                let byte_len = (wide.len() * 2) as u32;
                RegSetValueExW(
                    hkey,
                    val_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    byte_len,
                ) == 0
            } else {
                false
            }
        } else {
            let res = RegDeleteValueW(hkey, val_name.as_ptr());
            res == 0 || res == 2
        };
        RegCloseKey(hkey);
        ok
    }
}

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub zip_url: Option<String>,
    pub html_url: String,
}

fn parse_semver(s: &str) -> (u32, u32, u32) {
    let clean = s.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn check_for_update() -> Option<UpdateInfo> {
    let out = Command::new("curl.exe")
        .args([
            "-sL",
            "-m",
            "8",
            "-H",
            "User-Agent: ZOR-App",
            "-H",
            "Accept: application/vnd.github+json",
            GITHUB_LATEST_URL,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let tag = val.get("tag_name")?.as_str()?.trim();
    let current = parse_semver(env!("CARGO_PKG_VERSION"));
    let latest = parse_semver(tag);
    if latest <= current {
        return None;
    }

    let html_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/GEZEDOR/zor/releases/latest")
        .to_string();

    let zip_url = val
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|item| {
                let name = item.get("name")?.as_str()?;
                if name.to_ascii_lowercase().ends_with(".zip") {
                    item.get("browser_download_url")?.as_str().map(|s| s.to_string())
                } else {
                    None
                }
            })
        });

    Some(UpdateInfo {
        version: tag.to_string(),
        zip_url,
        html_url,
    })
}

/// Downloads the release zip, extracts `zor.exe`, and spawns a detached PowerShell
/// helper to swap the executable and restart ZOR once the current process exits.
pub fn download_and_launch_updater(info: &UpdateInfo) -> Result<(), String> {
    let Some(ref zip_url) = info.zip_url else {
        open_url(&info.html_url);
        return Err("No zip asset; opened release page".to_string());
    };

    let current_exe: PathBuf =
        std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    let temp_dir = std::env::temp_dir().join("zor_update");
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).map_err(|e| format!("mkdir failed: {e}"))?;
    let zip_path = temp_dir.join("zor_update.zip");

    let dl = Command::new("curl.exe")
        .args([
            "-sL",
            "-m",
            "120",
            "-H",
            "User-Agent: ZOR-App",
            "-o",
            &zip_path.to_string_lossy(),
            zip_url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("curl failed: {e}"))?;

    if !dl.success() || !zip_path.exists() {
        open_url(&info.html_url);
        return Err("Download failed".to_string());
    }

    let extract_dir = temp_dir.join("extracted");
    let extract_cmd = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        zip_path.display().to_string().replace('\'', "''"),
        extract_dir.display().to_string().replace('\'', "''"),
    );
    let ex = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &extract_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("extract failed: {e}"))?;
    if !ex.success() {
        open_url(&info.html_url);
        return Err("Extract failed".to_string());
    }

    let new_exe = if extract_dir.join("ZOR").join("zor.exe").exists() {
        extract_dir.join("ZOR").join("zor.exe")
    } else if extract_dir.join("zor.exe").exists() {
        extract_dir.join("zor.exe")
    } else {
        open_url(&info.html_url);
        return Err("zor.exe not found in archive".to_string());
    };

    let pid = std::process::id();
    let work_dir = current_exe
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| ".".to_string());

    let swap_script = format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 400; Copy-Item -LiteralPath '{}' -Destination '{}' -Force; Start-Process -FilePath '{}' -WorkingDirectory '{}'; Remove-Item -LiteralPath '{}' -Recurse -Force -ErrorAction SilentlyContinue",
        new_exe.display().to_string().replace('\'', "''"),
        current_exe.display().to_string().replace('\'', "''"),
        current_exe.display().to_string().replace('\'', "''"),
        work_dir.replace('\'', "''"),
        temp_dir.display().to_string().replace('\'', "''"),
    );

    Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &swap_script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("spawn updater failed: {e}"))?;

    Ok(())
}

pub fn open_url(url: &str) {
    let _ = Command::new("cmd.exe")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
