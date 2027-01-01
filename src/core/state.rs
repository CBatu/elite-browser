use std::{fs, path::PathBuf};

#[derive(Clone, Copy)]
pub struct Preferences {
    pub show_add: bool,
    pub language: Language,
    pub tab_mode: TabMode,
    pub focus_tunnel: bool,
    pub gesture_navigation: bool,
    pub theme: Theme,
    pub save_history: bool,
    pub close_all_shortcut: bool,
    pub search_width: u32,
    pub customize_toolbar: bool,
    pub toolbar_top: u32,
    pub toolbar_gap: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}
impl Theme {
    pub fn code(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabMode {
    Top,
    Vertical,
    Floating,
}

impl TabMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Vertical => "vertical",
            Self::Floating => "floating",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "top" | "fit" | "scroll" => Some(Self::Top),
            "vertical" => Some(Self::Vertical),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Tr,
    En,
    De,
    Es,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Tr => "tr",
            Self::En => "en",
            Self::De => "de",
            Self::Es => "es",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "tr" => Some(Self::Tr),
            "en" => Some(Self::En),
            "de" => Some(Self::De),
            "es" => Some(Self::Es),
            _ => None,
        }
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            show_add: false,
            language: Language::Tr,
            tab_mode: TabMode::Top,
            focus_tunnel: false,
            gesture_navigation: false,
            theme: Theme::Dark,
            save_history: true,
            close_all_shortcut: true,
            search_width: 0,
            customize_toolbar: false,
            toolbar_top: 0,
            toolbar_gap: 0,
        }
    }
}

fn path(name: &str) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("EliteBrowser").join(name))
}

pub(crate) fn read(name: &str) -> String {
    path(name)
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_default()
}

pub(crate) fn write(name: &str, value: &str) -> std::io::Result<()> {
    let path = path(name).ok_or_else(|| std::io::Error::other("Local app data unavailable"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, value)
}

pub fn theme_color() -> String {
    let value = read("theme-color.txt");
    let value = value.trim();
    if valid_theme_color(value) { value.to_owned() } else { "#55b6a0".to_owned() }
}

pub fn valid_theme_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn home_background() -> String {
    let value = read("home-background.txt");
    let value = value.trim();
    if valid_home_background(value) { value.to_owned() } else { "default".to_owned() }
}

pub fn valid_home_background(value: &str) -> bool {
    if matches!(value, "default" | "underw2" | "stp" | "sund") { return true; }
    let Some((mime, encoded)) = value.strip_prefix("image:data:image/").and_then(|rest| rest.split_once(";base64,")) else {
        return false;
    };
    matches!(mime, "jpeg" | "png" | "webp")
        && !encoded.is_empty()
        && encoded.len() <= 1_500_000
        && encoded.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
}

pub fn preferences() -> Preferences {
    let data = read("preferences.txt");
    let has_toolbar_preferences = data.lines().count() >= 10;
    let mut lines = data.lines();
    Preferences {
        show_add: lines.next() == Some("1"),
        language: lines
            .next()
            .and_then(Language::parse)
            .unwrap_or(Language::Tr),
        tab_mode: lines
            .next()
            .and_then(TabMode::parse)
            .unwrap_or(TabMode::Top),
        focus_tunnel: lines.next() == Some("1"),
        gesture_navigation: lines.next() == Some("1"),
        theme: lines.next().and_then(Theme::parse).unwrap_or(Theme::Dark),
        save_history: lines.next() != Some("0"),
        close_all_shortcut: {
            let previous = lines.next();
            !has_toolbar_preferences || previous != Some("0")
        },
        search_width: lines
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| (110..=4000).contains(n))
            .unwrap_or(0),
        customize_toolbar: lines.next() == Some("1"),
        toolbar_top: lines
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
            .min(160),
        toolbar_gap: lines
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
            .min(100),
    }
}

pub fn save_preferences(p: Preferences) -> std::io::Result<()> {
    write(
        "preferences.txt",
        &format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            u8::from(p.show_add),
            p.language.code(),
            p.tab_mode.code(),
            u8::from(p.focus_tunnel),
            u8::from(p.gesture_navigation),
            p.theme.code(),
            u8::from(p.save_history),
            u8::from(p.close_all_shortcut),
            p.search_width,
            u8::from(p.customize_toolbar),
            p.toolbar_top,
            p.toolbar_gap
        ),
    )
}

pub fn session() -> (usize, Vec<(String, bool)>) {
    let data = read("session.txt");
    let mut lines = data.lines();
    let active = lines.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let addresses = lines
        .filter_map(|line| {
            let (line, awake) = if let Some(hex) = line.strip_prefix("1:") {
                (hex, true)
            } else {
                (line.strip_prefix("0:").unwrap_or(line), false)
            };
            if line.len() % 2 != 0 || !line.is_ascii() {
                return None;
            }
            let bytes = (0..line.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&line[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            let address = String::from_utf8(bytes).ok()?;
            (address.starts_with("https://")
                || address.starts_with("http://")
                || address == crate::browser::NEW_TAB_ADDRESS
                || address == crate::browser::SETTINGS_ADDRESS
                || address == crate::browser::HISTORY_ADDRESS)
                .then_some((address, awake))
        })
        .collect();
    (active, addresses)
}

pub fn save_session(active: usize, addresses: &[(String, bool)]) -> std::io::Result<()> {
    let mut data = format!("{active}\n");
    for (address, awake) in addresses {
        data.push_str(if *awake { "1:" } else { "0:" });
        for byte in address.bytes() {
            data.push_str(&format!("{byte:02x}"));
        }
        data.push('\n');
    }
    write("session.txt", &data)
}
