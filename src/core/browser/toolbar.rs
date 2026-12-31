use super::{NEW_TAB_ADDRESS, UserEvent, localized_html};
use tao::{event_loop::EventLoopProxy, window::Window};
#[cfg(target_os = "windows")]
use webview2_com::{
    AcceleratorKeyPressedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP,
    },
};
#[cfg(target_os = "windows")]
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use wry::{Rect, WebView, WebViewBuilder, WebViewExtWindows};

pub const TOOLBAR_HEIGHT: u32 = 80;
static TOOLBAR_EXTRA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_toolbar_layout(top: u32, gap: u32, editing: bool) {
    use std::sync::atomic::Ordering;
    let top = top.min(160);
    let gap = gap.min(100);
    let scale_extra = ((top + gap) / 4).min(25);
    let scaled_height = (67 * scale_extra).div_ceil(100);
    TOOLBAR_EXTRA.store(
        top + gap + scaled_height + if editing { 16 } else { 0 },
        Ordering::Relaxed,
    );
}

pub fn toolbar_height() -> u32 {
    TOOLBAR_HEIGHT + TOOLBAR_EXTRA.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(target_os = "windows")]
static TAB_PANEL_TOGGLE_KEY_HELD: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub(super) fn native_panel_shortcut_value() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "true"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "false"
    }
}

#[cfg(target_os = "windows")]
pub(super) fn install_tab_panel_accelerator(view: &WebView, proxy: EventLoopProxy<UserEvent>) {
    use std::sync::atomic::Ordering;
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let mut key = 0;
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
            if unsafe { args.VirtualKey(&mut key) }.is_ok()
                && key == 0x59
                && unsafe { args.KeyEventKind(&mut kind) }.is_ok()
            {
                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP {
                    TAB_PANEL_TOGGLE_KEY_HELD.store(false, Ordering::Relaxed);
                } else if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && (unsafe { GetKeyState(VK_CONTROL.0 as i32) } & i16::MIN) != 0
                    && (unsafe { GetKeyState(VK_SHIFT.0 as i32) } & i16::MIN) == 0
                    && (unsafe { GetKeyState(VK_MENU.0 as i32) } & i16::MIN) == 0
                    && crate::state::preferences().tab_mode == crate::state::TabMode::Floating
                    && !TAB_PANEL_TOGGLE_KEY_HELD.swap(true, Ordering::Relaxed)
                {
                    let _ = unsafe { args.SetHandled(true) };
                    let _ = proxy.send_event(UserEvent::TabPanelToggle);
                }
            }
        }
        Ok(())
    }));
    let mut token = Default::default();
    let _ = unsafe {
        view.controller()
            .add_AcceleratorKeyPressed(&handler, &mut token)
    };
}

pub fn create_toolbar(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    bounds: Rect,
) -> wry::Result<WebView> {
    let prefs = crate::state::preferences();
    let accelerator_proxy = proxy.clone();
    let view = WebViewBuilder::new()
        .with_bounds(bounds)
        .with_html(
            localized_html(include_str!("../../ui/browser_ui.html"))
                .replace(
                    "__CUSTOMIZE_TOOLBAR__",
                    if prefs.customize_toolbar {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__CLOSE_SHORTCUT__",
                    if prefs.close_all_shortcut {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace("__SEARCH_WIDTH__", &prefs.search_width.to_string())
                .replace("__TOOLBAR_TOP__", &prefs.toolbar_top.to_string())
                .replace("__TOOLBAR_GAP__", &prefs.toolbar_gap.to_string())
                .replace(
                    "__FOCUS_ENABLED__",
                    if crate::state::preferences().focus_tunnel {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace("__NATIVE_PANEL_SHORTCUT__", native_panel_shortcut_value()),
        )
        .with_ipc_handler(move |request| {
            let message = request.body();
            let event = if let Some(address) = message.strip_prefix("navigate:") {
                Some(UserEvent::Navigate(resolve_address(address)))
            } else if let Some(value) = message.strip_prefix("save-shortcuts:") {
                Some(UserEvent::ShortcutsChanged(value.to_owned()))
            } else if let Some(value) = message.strip_prefix("resource-details:") {
                Some(UserEvent::ResourceDetails(value == "1"))
            } else if message == "downloads" {
                Some(UserEvent::ToggleDownloads)
            } else if message == "settings" {
                Some(UserEvent::ToggleSettingsPanel)
            } else if message == "focus-tunnel" {
                Some(UserEvent::ToggleFocusTunnel)
            } else if message == "toolbar-ready" {
                Some(UserEvent::ToolbarReady)
            } else if message == "new" {
                Some(UserEvent::NewTab(NEW_TAB_ADDRESS.to_owned()))
            } else if message == "close-all" {
                Some(UserEvent::CloseAllTabs)
            } else if let Some(value) = message.strip_prefix("toolbar-layout:") {
                let mut parts = value.split(':');
                match (
                    parts.next().and_then(|v| v.parse::<u32>().ok()),
                    parts.next().and_then(|v| v.parse::<u32>().ok()),
                    parts.next(),
                ) {
                    (Some(top), Some(gap), Some(save)) if top <= 160 && gap <= 100 => {
                        Some(UserEvent::ToolbarLayout {
                            top,
                            gap,
                            save: save == "1",
                        })
                    }
                    _ => None,
                }
            } else if let Some(width) = message
                .strip_prefix("search-width:")
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|n| *n == 0 || (110..=4000).contains(n))
            {
                Some(UserEvent::SetSearchWidth(width))
            } else if let Some(id) = message
                .strip_prefix("add-shortcut:")
                .and_then(|v| v.parse().ok())
            {
                Some(UserEvent::AddTabShortcut(id))
            } else if message == "close" {
                Some(UserEvent::CloseTab(usize::MAX))
            } else if let Some(index) = message
                .strip_prefix("close:")
                .and_then(|value| value.parse().ok())
            {
                Some(UserEvent::CloseTab(index))
            } else if let Some(index) = message
                .strip_prefix("awake:")
                .and_then(|value| value.parse().ok())
            {
                Some(UserEvent::ToggleKeepAwake(index))
            } else if message == "back" {
                Some(UserEvent::Back)
            } else if message == "forward" {
                Some(UserEvent::Forward)
            } else if message == "reload" {
                Some(UserEvent::Reload)
            } else if message == "focus" {
                Some(UserEvent::FocusAddress)
            } else if message == "minimize" {
                Some(UserEvent::MinimizeWindow)
            } else if message == "maximize" {
                Some(UserEvent::ToggleMaximizeWindow)
            } else if message == "window-close" {
                Some(UserEvent::CloseWindow)
            } else if message == "drag-window" {
                Some(UserEvent::DragWindow)
            } else {
                message
                    .strip_prefix("switch:")
                    .and_then(|index| index.parse().ok())
                    .map(UserEvent::SwitchTab)
            };

            if let Some(event) = event {
                let _ = proxy.send_event(event);
            }
        })
        .build_as_child(window)?;
    #[cfg(target_os = "windows")]
    install_tab_panel_accelerator(&view, accelerator_proxy);
    Ok(view)
}

pub fn resolve_address(input: &str) -> String {
    let value = input.trim();
    if value.is_empty() {
        return "https://www.google.com".to_owned();
    }
    if value.starts_with("http://") || value.starts_with("https://") {
        return value.to_owned();
    }
    let looks_like_host = value.contains('.')
        || value.contains(':')
        || value == "localhost"
        || value.parse::<std::net::IpAddr>().is_ok();
    if value.contains(' ') || !looks_like_host {
        return format!(
            "https://www.google.com/search?q={}",
            encode_search_query(value)
        );
    }
    format!("https://{value}")
}

fn encode_search_query(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}
