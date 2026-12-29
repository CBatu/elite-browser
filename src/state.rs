use std::{fs, path::PathBuf};

#[derive(Clone, Copy)]
pub struct Preferences {
    pub show_add: bool,
    pub language: Language,
    pub tab_mode: TabMode,
    pub focus_tunnel: bool,
    pub gesture_navigation: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabMode {
    Fit,
    Scroll,
}

impl TabMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Fit => "fit",
            Self::Scroll => "scroll",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "fit" => Some(Self::Fit),
            "scroll" => Some(Self::Scroll),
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
            tab_mode: TabMode::Fit,
            focus_tunnel: false,
            gesture_navigation: false,
        }
    }
}

fn path(name: &str) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("EliteBrowser").join(name))
}

fn read(name: &str) -> String {
    path(name)
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_default()
}

fn write(name: &str, value: &str) -> std::io::Result<()> {
    let path = path(name).ok_or_else(|| std::io::Error::other("Local app data unavailable"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, value)
}

pub fn preferences() -> Preferences {
    let data = read("preferences.txt");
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
            .unwrap_or(TabMode::Fit),
        focus_tunnel: lines.next() == Some("1"),
        gesture_navigation: lines.next() == Some("1"),
    }
}

pub fn save_preferences(p: Preferences) -> std::io::Result<()> {
    write(
        "preferences.txt",
        &format!(
            "{}\n{}\n{}\n{}\n{}",
            u8::from(p.show_add),
            p.language.code(),
            p.tab_mode.code(),
            u8::from(p.focus_tunnel),
            u8::from(p.gesture_navigation)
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
                || address == crate::browser::SETTINGS_ADDRESS)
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
