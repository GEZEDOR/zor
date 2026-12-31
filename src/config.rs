use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiLanguage {
    Ru,
    En,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentColor {
    Purple,
    Windows,
    Blue,
    Pink,
    Emerald,
    Orange,
    Custom { r: u8, g: u8, b: u8 },
}

impl AccentColor {
    pub const PRESETS: &'static [AccentColor] = &[
        AccentColor::Purple,
        AccentColor::Windows,
        AccentColor::Blue,
        AccentColor::Pink,
        AccentColor::Emerald,
        AccentColor::Orange,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivationMode {
    PushToTalk,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguageMode {
    Auto,
    Ru,
    En,
}

impl LanguageMode {
    pub fn badge(self) -> &'static str {
        match self {
            LanguageMode::Auto => "AUTO",
            LanguageMode::Ru => "RU",
            LanguageMode::En => "EN",
        }
    }

    pub fn next(self) -> Self {
        match self {
            LanguageMode::Auto => LanguageMode::Ru,
            LanguageMode::Ru => LanguageMode::En,
            LanguageMode::En => LanguageMode::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PunctuationMode {
    Auto,
    VoiceCommands,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PasteMethod {
    DirectType,
    Clipboard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomHotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub vk: u16,
}

impl CustomHotkey {
    pub const CTRL_SPACE: Self = Self {
        ctrl: true,
        alt: false,
        shift: false,
        vk: 0x20, // VK_SPACE
    };

    pub fn label(self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        parts.push(vk_name(self.vk));
        parts.join(" + ")
    }
}

impl Default for CustomHotkey {
    fn default() -> Self {
        Self::CTRL_SPACE
    }
}

pub fn vk_name(vk: u16) -> String {
    match vk {
        0x04 => "Mouse Middle".to_string(),
        0x05 => "Mouse 4".to_string(),
        0x06 => "Mouse 5".to_string(),
        0x20 => "Space".to_string(),
        0x09 => "Tab".to_string(),
        0x14 => "CapsLock".to_string(),
        0x13 => "Pause".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x21 => "PgUp".to_string(),
        0x22 => "PgDn".to_string(),
        0xA2 => "Left Ctrl".to_string(),
        0xA3 => "Right Ctrl".to_string(),
        0xA4 => "Left Alt".to_string(),
        0xA5 => "Right Alt".to_string(),
        0xA0 => "Left Shift".to_string(),
        0xA1 => "Right Shift".to_string(),
        0xA6 => "Browser Back".to_string(),
        0xA7 => "Browser Forward".to_string(),
        0xAD => "Volume Mute".to_string(),
        0xAE => "Volume Down".to_string(),
        0xAF => "Volume Up".to_string(),
        0xB0 => "Media Next".to_string(),
        0xB1 => "Media Prev".to_string(),
        0xB2 => "Media Stop".to_string(),
        0xB3 => "Media Play/Pause".to_string(),
        0xC0 => "~".to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        _ => format!("Key(0x{vk:02X})"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppTargetBinding {
    pub display_name: String,
    pub process_name: String,
    pub hotkey: CustomHotkey,
    #[serde(default = "default_true")]
    pub press_enter: bool,
    #[serde(default = "default_true")]
    pub return_focus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayAnchor {
    BottomCenter,
    TopCenter,
    BottomRight,
    BottomLeft,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayStyle {
    Card,
    Compact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayBgMode {
    Theme,
    AccentTint,
    Custom { r: u8, g: u8, b: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayBorderStyle {
    Subtle,
    Accent,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayIndicator {
    Dot,
    Wave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayCorners {
    Sharp,
    Medium,
    Pill,
}

impl OverlayCorners {
    pub fn radius_dip(self) -> f32 {
        match self {
            OverlayCorners::Sharp => 6.0,
            OverlayCorners::Medium => 14.0,
            OverlayCorners::Pill => 24.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlayAppearance {
    #[serde(default = "default_overlay_bg")]
    pub bg: OverlayBgMode,
    #[serde(default = "default_overlay_opacity")]
    pub opacity: u8,
    #[serde(default = "default_overlay_border")]
    pub border: OverlayBorderStyle,
    #[serde(default = "default_overlay_font_size")]
    pub font_size: u8,
    #[serde(default = "default_overlay_corners")]
    pub corners: OverlayCorners,
    #[serde(default = "default_overlay_indicator")]
    pub indicator: OverlayIndicator,
}

fn default_overlay_bg() -> OverlayBgMode {
    OverlayBgMode::Theme
}
fn default_overlay_opacity() -> u8 {
    96
}
fn default_overlay_border() -> OverlayBorderStyle {
    OverlayBorderStyle::Subtle
}
fn default_overlay_font_size() -> u8 {
    15
}
fn default_overlay_corners() -> OverlayCorners {
    OverlayCorners::Medium
}
fn default_overlay_indicator() -> OverlayIndicator {
    OverlayIndicator::Dot
}

impl Default for OverlayAppearance {
    fn default() -> Self {
        Self {
            bg: default_overlay_bg(),
            opacity: default_overlay_opacity(),
            border: default_overlay_border(),
            font_size: default_overlay_font_size(),
            corners: default_overlay_corners(),
            indicator: default_overlay_indicator(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlayGeometry {
    pub width: Option<i32>,
    pub height: Option<i32>,
    #[serde(default = "default_anchor")]
    pub anchor: OverlayAnchor,
    #[serde(default = "default_style")]
    pub style: OverlayStyle,
    pub offset_x: i32,
    pub bottom_margin: i32,
}

fn default_anchor() -> OverlayAnchor {
    OverlayAnchor::BottomCenter
}

fn default_style() -> OverlayStyle {
    OverlayStyle::Card
}

impl Default for OverlayGeometry {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            anchor: OverlayAnchor::BottomCenter,
            style: OverlayStyle::Card,
            offset_x: 0,
            bottom_margin: 68,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_ui_lang")]
    pub ui_language: UiLanguage,
    #[serde(default = "default_theme_mode")]
    pub theme: ThemeMode,
    #[serde(default = "default_accent_color")]
    pub accent: AccentColor,
    pub mode: ActivationMode,
    pub language: LanguageMode,
    #[serde(default)]
    pub custom_hotkey: CustomHotkey,
    #[serde(default)]
    pub secondary_hotkey: Option<CustomHotkey>,
    #[serde(default = "default_paste_method")]
    pub paste_method: PasteMethod,
    #[serde(default = "default_punctuation")]
    pub punctuation: PunctuationMode,
    #[serde(default = "default_true")]
    pub auto_capitalize: bool,
    #[serde(default)]
    pub confirm_before_paste: bool,
    #[serde(default = "default_true")]
    pub save_history: bool,
    #[serde(default = "default_history_limit")]
    pub history_limit: usize,
    #[serde(default = "default_true")]
    pub show_copy_btn: bool,
    #[serde(default = "default_true")]
    pub ctrl_c_copies: bool,
    #[serde(default = "default_true", alias = "auto_check_updates")]
    pub auto_update: bool,
    #[serde(default)]
    pub voice_send_enabled: bool,
    #[serde(default = "default_voice_send_words")]
    pub voice_send_words: String,
    #[serde(default = "default_true")]
    pub voice_send_enter: bool,
    #[serde(default)]
    pub app_targets: Vec<AppTargetBinding>,
    #[serde(default)]
    pub overlay_geom: OverlayGeometry,
    #[serde(default)]
    pub overlay_look: OverlayAppearance,
}

fn default_voice_send_words() -> String {
    "Отправить | Send".to_string()
}

fn default_ui_lang() -> UiLanguage {
    UiLanguage::En
}

fn default_theme_mode() -> ThemeMode {
    ThemeMode::System
}

fn default_accent_color() -> AccentColor {
    AccentColor::Purple
}

fn default_paste_method() -> PasteMethod {
    PasteMethod::Clipboard
}

fn default_punctuation() -> PunctuationMode {
    PunctuationMode::Auto
}

fn default_true() -> bool {
    true
}

fn default_history_limit() -> usize {
    100
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ui_language: UiLanguage::En,
            theme: ThemeMode::System,
            accent: AccentColor::Purple,
            mode: ActivationMode::Toggle,
            language: LanguageMode::Auto,
            custom_hotkey: CustomHotkey::CTRL_SPACE,
            secondary_hotkey: None,
            paste_method: PasteMethod::Clipboard,
            punctuation: PunctuationMode::Auto,
            auto_capitalize: true,
            confirm_before_paste: false,
            save_history: true,
            history_limit: default_history_limit(),
            show_copy_btn: true,
            ctrl_c_copies: true,
            auto_update: true,
            voice_send_enabled: false,
            voice_send_words: default_voice_send_words(),
            voice_send_enter: true,
            app_targets: Vec::new(),
            overlay_geom: OverlayGeometry::default(),
            overlay_look: OverlayAppearance::default(),
        }
    }
}

impl AppConfig {
    pub fn app_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn path() -> PathBuf {
        Self::app_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&text) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), json);
        }
    }
}
