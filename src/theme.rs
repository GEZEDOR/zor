use crate::config::{AccentColor, ThemeMode};
use crate::d2d::rgba;
use std::ptr;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_hkcu_dword(subkey: &str, value_name: &str) -> Option<u32> {
    unsafe {
        let mut hkey: HKEY = ptr::null_mut();
        let sk = to_wide(subkey);
        if RegOpenKeyExW(HKEY_CURRENT_USER, sk.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let vn = to_wide(value_name);
        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let mut reg_type: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            ptr::null(),
            &mut reg_type,
            &mut data as *mut u32 as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if status == 0 { Some(data) } else { None }
    }
}

pub fn windows_is_dark() -> bool {
    match read_hkcu_dword(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
    ) {
        Some(0) => true,
        Some(_) => false,
        None => true,
    }
}

pub fn windows_accent_rgb() -> (u8, u8, u8) {
    // DWM AccentColor is stored as ABGR (0xAABBGGRR)
    if let Some(abgr) = read_hkcu_dword(r"Software\Microsoft\Windows\DWM", "AccentColor") {
        let r = (abgr & 0xFF) as u8;
        let g = ((abgr >> 8) & 0xFF) as u8;
        let b = ((abgr >> 16) & 0xFF) as u8;
        if r > 0 || g > 0 || b > 0 {
            return (r, g, b);
        }
    }
    (139, 92, 246)
}

pub fn accent_rgb(accent: AccentColor) -> (u8, u8, u8) {
    match accent {
        AccentColor::Purple => (139, 92, 246),  // #8B5CF6
        AccentColor::Windows => windows_accent_rgb(),
        AccentColor::Blue => (59, 130, 246),    // #3B82F6
        AccentColor::Pink => (236, 72, 153),    // #EC4899
        AccentColor::Emerald => (16, 185, 129), // #10B981
        AccentColor::Orange => (249, 115, 22),  // #F97316
        AccentColor::Custom { r, g, b } => (r, g, b),
    }
}

#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub bg: D2D1_COLOR_F,
    pub bg_rgb: (u8, u8, u8),
    pub surface: D2D1_COLOR_F,
    pub surface_hover: D2D1_COLOR_F,
    pub input_bg: D2D1_COLOR_F,
    pub input_bg_rgb: (u8, u8, u8),
    pub border: D2D1_COLOR_F,
    pub divider: D2D1_COLOR_F,
    pub text: D2D1_COLOR_F,
    pub text_rgb: (u8, u8, u8),
    pub text_secondary: D2D1_COLOR_F,
    pub text_muted: D2D1_COLOR_F,
    pub accent: D2D1_COLOR_F,
    pub accent_soft: D2D1_COLOR_F,
    pub accent_text: D2D1_COLOR_F,
    pub toggle_off: D2D1_COLOR_F,
    pub knob: D2D1_COLOR_F,
}

impl ThemePalette {
    pub fn resolve(mode: ThemeMode, accent: AccentColor) -> Self {
        let is_dark = match mode {
            ThemeMode::System => windows_is_dark(),
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
        };
        let (ar, ag, ab) = accent_rgb(accent);

        if is_dark {
            let soft_r = (22.0 + ar as f32 * 0.22).min(255.0) as u8;
            let soft_g = (20.0 + ag as f32 * 0.22).min(255.0) as u8;
            let soft_b = (28.0 + ab as f32 * 0.24).min(255.0) as u8;
            Self {
                is_dark: true,
                bg: rgba(17, 17, 21, 1.0),
                bg_rgb: (17, 17, 21),
                surface: rgba(24, 24, 31, 1.0),
                surface_hover: rgba(34, 34, 44, 1.0),
                input_bg: rgba(26, 26, 34, 1.0),
                input_bg_rgb: (26, 26, 34),
                border: rgba(44, 44, 58, 1.0),
                divider: rgba(34, 34, 44, 1.0),
                text: rgba(245, 246, 250, 1.0),
                text_rgb: (245, 246, 250),
                text_secondary: rgba(182, 188, 204, 1.0),
                text_muted: rgba(128, 134, 152, 1.0),
                accent: rgba(ar, ag, ab, 1.0),
                accent_soft: rgba(soft_r, soft_g, soft_b, 1.0),
                accent_text: rgba(244, 240, 255, 1.0),
                toggle_off: rgba(48, 48, 62, 1.0),
                knob: rgba(246, 247, 250, 1.0),
            }
        } else {
            let soft_r = (242.0 - (255.0 - ar as f32) * 0.14).clamp(200.0, 255.0) as u8;
            let soft_g = (242.0 - (255.0 - ag as f32) * 0.14).clamp(200.0, 255.0) as u8;
            let soft_b = (246.0 - (255.0 - ab as f32) * 0.14).clamp(200.0, 255.0) as u8;
            Self {
                is_dark: false,
                bg: rgba(246, 246, 250, 1.0),
                bg_rgb: (246, 246, 250),
                surface: rgba(255, 255, 255, 1.0),
                surface_hover: rgba(236, 236, 244, 1.0),
                input_bg: rgba(255, 255, 255, 1.0),
                input_bg_rgb: (255, 255, 255),
                border: rgba(214, 216, 228, 1.0),
                divider: rgba(226, 228, 238, 1.0),
                text: rgba(24, 24, 32, 1.0),
                text_rgb: (24, 24, 32),
                text_secondary: rgba(74, 78, 94, 1.0),
                text_muted: rgba(124, 128, 144, 1.0),
                accent: rgba(ar, ag, ab, 1.0),
                accent_soft: rgba(soft_r, soft_g, soft_b, 1.0),
                accent_text: rgba(ar.saturating_sub(25), ag.saturating_sub(25), ab.saturating_sub(20), 1.0),
                toggle_off: rgba(196, 200, 214, 1.0),
                knob: rgba(255, 255, 255, 1.0),
            }
        }
    }
}
