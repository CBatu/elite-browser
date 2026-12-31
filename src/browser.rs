use tao::{event_loop::EventLoopProxy, window::Window};
#[cfg(target_os = "windows")]
use webview2_com::{
    AcceleratorKeyPressedEventHandler, ClearBrowsingDataCompletedHandler, CoTaskMemPWSTR,
    ContainsFullScreenElementChangedEventHandler, GetProcessExtendedInfosCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY, ICoreWebView2_2, ICoreWebView2_3,
        ICoreWebView2_13, ICoreWebView2Environment8, ICoreWebView2Environment13,
        ICoreWebView2Profile2,
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP,
    },
    TrySuspendCompletedHandler,
};
#[cfg(target_os = "windows")]
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::{
            ProcessStatus::{
                GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
            },
            Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ},
        },
        UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT},
    },
    core::Interface,
};
#[cfg(target_os = "windows")]
use wry::{MemoryUsageLevel, WebViewExtWindows};
use wry::{
    Rect, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize},
};

pub const NEW_TAB_ADDRESS: &str = "elite://newtab";
pub const SETTINGS_ADDRESS: &str = "elite://settings";
pub const HISTORY_ADDRESS: &str = "elite://history";

fn localized_html(template: &str) -> String {
    template
        .replace("__THEME_CSS__", include_str!("theme.css"))
        .replace("__THEME__", crate::state::preferences().theme.code())
        .replace("__I18N__", include_str!("i18n.js"))
        .replace("__SITE_ICONS__", include_str!("site_icons.js"))
        .replace("__TAB_RENDERER__", include_str!("tab_renderer.js"))
        .replace("__LANG__", crate::state::preferences().language.code())
        .replace("__TAB_MODE__", crate::state::preferences().tab_mode.code())
}

#[derive(Debug)]
pub enum UserEvent {
    PageLoadFinished(usize),
    SetTheme(crate::state::Theme),
    SetSaveHistory(bool),
    OpenHistoryPage,
    ClearHistory(usize),
    DeleteHistory {
        tab_id: usize,
        url: String,
        visited: u64,
    },
    OpenHistory(usize),
    PageDiscardEligibility(usize, bool),
    InternalTabInteracted(usize),
    #[cfg(feature = "benchmark")]
    BenchmarkMark(String, std::time::Instant),
    PageFullscreen {
        tab_id: usize,
        enabled: bool,
    },
    FullscreenActivity,
    FullscreenControl(String),
    FullscreenState {
        tab_id: usize,
        json: String,
    },
    SetFocusTunnel(bool),
    SetGestureNavigation(bool),
    ToggleFocusTunnel,
    NavigationOptionsReady {
        tab_id: usize,
    },
    ResourceDetails(bool),
    ResourceUpdate(crate::resources::Sample),
    ShortcutsChanged(String),
    AddTabShortcut(usize),
    SetShowAdd(bool),
    SetCloseAllShortcut(bool),
    SetToolbarCustomization(bool),
    ToolbarLayout {
        top: u32,
        gap: u32,
        save: bool,
    },
    SetSearchWidth(u32),
    CloseAllTabs,
    ConfirmCloseAllTabs(bool),
    SetLanguage(crate::state::Language),
    SetTabMode(crate::state::TabMode),
    TabPanelMove(i32, i32),
    TabPanelResize(String, i32, i32),
    TabPanelCollapse,
    TabPanelToggle,
    TabPanelContext(Option<u32>),
    ToggleSettingsPanel,
    CloseSettingsPanel,
    ToolbarReady,
    ClearBrowsingData {
        tab_id: usize,
    },
    BrowsingDataCleared {
        tab_id: usize,
        success: bool,
        all: bool,
    },
    Navigate(String),
    Back,
    Forward,
    Reload,
    NewTab(String),
    NewBackgroundTab(String),
    CloseTab(usize),
    ToggleKeepAwake(usize),
    SwitchTab(usize),
    SwitchRelative(i8),
    SwitchLastTab,
    FocusAddress,
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,
    DragWindow,
    PageReady {
        tab_id: usize,
    },
    MemoryUpdate {
        tab_id: usize,
        bytes: u64,
        limit: Option<u64>,
    },
    ProcessMemoryUpdate {
        tab_id: usize,
        bytes: u64,
    },
    AddressChanged {
        tab_id: usize,
        address: String,
    },
    NavigationStarted {
        tab_id: usize,
        address: String,
    },
    IconChanged {
        tab_id: usize,
        icon: String,
    },
    TitleChanged {
        tab_id: usize,
        title: String,
    },
}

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

pub fn confirmation_bounds(width: u32, height: u32) -> Rect {
    Rect {
        position: LogicalPosition::new(0, 0).into(),
        size: LogicalSize::new(width.max(1), height.max(1)).into(),
    }
}

pub fn create_close_confirmation(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    width: u32,
    height: u32,
) -> wry::Result<WebView> {
    WebViewBuilder::new()
        .with_bounds(confirmation_bounds(width, height))
        .with_visible(false)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_html(localized_html(include_str!("close_confirmation.html")))
        .with_ipc_handler(move |request| {
            let choice = match request.body().as_str() {
                "confirm-close-tabs" => Some(true),
                "cancel-close-tabs" => Some(false),
                _ => None,
            };
            if let Some(confirmed) = choice {
                let _ = proxy.send_event(UserEvent::ConfirmCloseAllTabs(confirmed));
            }
        })
        .build_as_child(window)
}

pub fn settings_panel_width(width: u32) -> u32 {
    380.min(width / 2).max(1)
}

pub fn settings_panel_bounds(width: u32, height: u32) -> Rect {
    let panel_width = settings_panel_width(width);
    Rect {
        position: LogicalPosition::new(width.saturating_sub(panel_width), toolbar_height()).into(),
        size: LogicalSize::new(panel_width, height.saturating_sub(toolbar_height()).max(1)).into(),
    }
}

pub fn toolbar_bounds(width: u32) -> Rect {
    Rect {
        position: LogicalPosition::new(0, 0).into(),
        size: LogicalSize::new(width, toolbar_height()).into(),
    }
}

static TAB_PANEL_COLLAPSED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn tab_panel_bounds(mode: crate::state::TabMode, width: u32, height: u32, collapsed: bool) -> Rect {
    use std::sync::atomic::Ordering;
    match mode {
        crate::state::TabMode::Top => Rect {
            position: LogicalPosition::new(0, 0).into(),
            size: LogicalSize::new(1, 1).into(),
        },
        crate::state::TabMode::Vertical => Rect {
            position: LogicalPosition::new(0, 0).into(),
            size: LogicalSize::new(if collapsed { 54 } else { 232 }, height.max(1)).into(),
        },
        crate::state::TabMode::Floating => {
            let panel_width = TAB_PANEL_WIDTH.load(Ordering::Relaxed).min(width.saturating_sub(20)).max(180.min(width.max(1)));
            let panel_height = TAB_PANEL_HEIGHT.load(Ordering::Relaxed).min(height.saturating_sub(20)).max(140.min(height.max(1)));
            let x = TAB_PANEL_X.load(Ordering::Relaxed).min(width.saturating_sub(panel_width));
            let y = TAB_PANEL_Y.load(Ordering::Relaxed).min(height.saturating_sub(panel_height));
            Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(panel_width, panel_height).into() }
        }
    }
}

pub fn tab_panel_context_bounds(width: u32, height: u32, y: u32) -> Rect {
    let _ = y;
    Rect {
        position: LogicalPosition::new(0, 0).into(),
        size: LogicalSize::new(width.min(232).max(54), height.max(1)).into(),
    }
}

static TAB_PANEL_X: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(80);
static TAB_PANEL_Y: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(120);
static TAB_PANEL_WIDTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(270);
static TAB_PANEL_HEIGHT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(420);

pub fn move_tab_panel(dx: i32, dy: i32, width: u32, height: u32) {
    use std::sync::atomic::Ordering;
    let x = TAB_PANEL_X.load(Ordering::Relaxed) as i32;
    let y = TAB_PANEL_Y.load(Ordering::Relaxed) as i32;
    let panel_width = TAB_PANEL_WIDTH.load(Ordering::Relaxed);
    let panel_height = TAB_PANEL_HEIGHT.load(Ordering::Relaxed);
    TAB_PANEL_X.store((x + dx).max(0).min(width.saturating_sub(panel_width) as i32) as u32, Ordering::Relaxed);
    TAB_PANEL_Y.store((y + dy).max(0).min(height.saturating_sub(panel_height) as i32) as u32, Ordering::Relaxed);
}

pub fn resize_tab_panel(edge: &str, dx: i32, dy: i32, width: u32, height: u32) {
    use std::sync::atomic::Ordering;
    let old_x = TAB_PANEL_X.load(Ordering::Relaxed) as i32;
    let old_y = TAB_PANEL_Y.load(Ordering::Relaxed) as i32;
    let old_w = TAB_PANEL_WIDTH.load(Ordering::Relaxed) as i32;
    let old_h = TAB_PANEL_HEIGHT.load(Ordering::Relaxed) as i32;
    let min_w = 190.min(width.max(1)) as i32;
    let min_h = 150.min(height.max(1)) as i32;
    let max_w = (width as i32 - old_x).max(min_w);
    let max_h = (height as i32 - old_y).max(min_h);
    let west = edge.contains('w');
    let north = edge.contains('n');
    let next_w = (old_w + if west { -dx } else { dx }).clamp(min_w, max_w);
    let next_h = (old_h + if north { -dy } else { dy }).clamp(min_h, max_h);
    let next_x = if west { old_x + old_w - next_w } else { old_x };
    let next_y = if north { old_y + old_h - next_h } else { old_y };
    TAB_PANEL_X.store(next_x.max(0) as u32, Ordering::Relaxed);
    TAB_PANEL_Y.store(next_y.max(0) as u32, Ordering::Relaxed);
    TAB_PANEL_WIDTH.store(next_w.max(min_w) as u32, Ordering::Relaxed);
    TAB_PANEL_HEIGHT.store(next_h.max(min_h) as u32, Ordering::Relaxed);
}

pub fn create_tab_panel(window: &Window, proxy: EventLoopProxy<UserEvent>, width: u32, height: u32) -> wry::Result<WebView> {
    let mode = crate::state::preferences().tab_mode;
    let prefs = crate::state::preferences();
    let html = localized_html(include_str!("tab_panel.html"))
        .replace("__MODE__", mode.code())
        .replace("__CLOSE_SHORTCUT__", if prefs.close_all_shortcut { "true" } else { "false" })
        .replace("__NATIVE_PANEL_SHORTCUT__", native_panel_shortcut_value());
    let accelerator_proxy = proxy.clone();
    let view = WebViewBuilder::new()
        .with_bounds(tab_panel_bounds(mode, width, height, false))
        .with_focused(false)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_html(html)
        .with_ipc_handler(move |request| {
            let message = request.body();
            let event = if let Some(value) = message.strip_prefix("switch:").and_then(|v| v.parse().ok()) { Some(UserEvent::SwitchTab(value)) }
            else if let Some(value) = message.strip_prefix("close:").and_then(|v| v.parse().ok()) { Some(UserEvent::CloseTab(value)) }
            else if message == "new" { Some(UserEvent::NewTab(NEW_TAB_ADDRESS.to_owned())) }
            else if message == "close-all" { Some(UserEvent::CloseAllTabs) }
            else if message == "panel-ready" { Some(UserEvent::ToolbarReady) }
            else if message == "panel-collapse" { Some(UserEvent::TabPanelCollapse) }
            else if message == "panel-toggle" { Some(UserEvent::TabPanelToggle) }
            else if let Some(value) = message.strip_prefix("panel-context:open:").and_then(|v| v.parse().ok()) { Some(UserEvent::TabPanelContext(Some(value))) }
            else if message == "panel-context:close" { Some(UserEvent::TabPanelContext(None)) }
            else if message == "minimize" { Some(UserEvent::MinimizeWindow) }
            else if message == "maximize" { Some(UserEvent::ToggleMaximizeWindow) }
            else if message == "window-close" { Some(UserEvent::CloseWindow) }
            else if let Some(value) = message.strip_prefix("panel-move:") {
                let mut parts = value.split(':');
                match (parts.next().and_then(|v| v.parse().ok()), parts.next().and_then(|v| v.parse().ok())) {
                    (Some(x), Some(y)) => Some(UserEvent::TabPanelMove(x, y)), _ => None,
                }
            } else { None };
            let event = event.or_else(|| message.strip_prefix("panel-resize:").and_then(|value| {
                let mut parts = value.split(':');
                let edge = parts.next()?.to_owned();
                let dx = parts.next()?.parse().ok()?;
                let dy = parts.next()?.parse().ok()?;
                Some(UserEvent::TabPanelResize(edge, dx, dy))
            }));
            if let Some(event) = event { let _ = proxy.send_event(event); }
        })
        .build_as_child(window)?;
    #[cfg(target_os = "windows")]
    install_tab_panel_accelerator(&view, accelerator_proxy);
    Ok(view)
}

pub fn resource_panel_bounds(width: u32) -> Rect {
    let panel_width = 270.min(width.saturating_sub(12)).max(1);
    Rect {
        position: LogicalPosition::new(width.saturating_sub(panel_width + 8), toolbar_height())
            .into(),
        size: LogicalSize::new(panel_width, 220).into(),
    }
}

pub fn create_resource_panel(
    window: &Window,
    width: u32,
    initial_script: &str,
) -> wry::Result<WebView> {
    let html = localized_html(include_str!("resource_panel.html"))
        .replace("__INITIAL_RESOURCES__", initial_script);
    WebViewBuilder::new()
        .with_bounds(resource_panel_bounds(width))
        .with_focused(false)
        .with_background_color((23, 23, 23, 255))
        .with_html(html)
        .build_as_child(window)
}

pub fn page_bounds(width: u32, height: u32) -> Rect {
    let vertical = crate::state::preferences().tab_mode == crate::state::TabMode::Vertical;
    let collapsed = TAB_PANEL_COLLAPSED.load(std::sync::atomic::Ordering::Relaxed);
    let left = if vertical {
        if collapsed { 54 } else { 232 }
    } else {
        0
    };
    Rect {
        position: LogicalPosition::new(left, toolbar_height()).into(),
        size: LogicalSize::new(width.saturating_sub(left).max(1), height.saturating_sub(toolbar_height()).max(1)).into(),
    }
}

pub fn set_tab_panel_collapsed(collapsed: bool) {
    TAB_PANEL_COLLAPSED.store(collapsed, std::sync::atomic::Ordering::Relaxed);
}

pub fn focus_bounds(physical_width: u32, physical_height: u32) -> Rect {
    Rect {
        position: PhysicalPosition::new(0, 0).into(),
        size: PhysicalSize::new(physical_width.max(1), physical_height.max(1)).into(),
    }
}

pub fn page_fullscreen_bounds(window: &Window) -> Rect {
    // A WebView is a child of the Tao window, so its bounds must match the
    // parent's client area. Monitor dimensions can include pixels outside the
    // client area (especially after maximizing and then entering fullscreen).
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::GetClientRect};

        let hwnd = windows::Win32::Foundation::HWND(window.hwnd() as *mut std::ffi::c_void);
        let mut rect = RECT::default();
        if unsafe { GetClientRect(hwnd, &mut rect) }.is_ok() {
            let width = (rect.right - rect.left).max(1) as u32;
            let height = (rect.bottom - rect.top).max(1) as u32;
            return focus_bounds(width, height);
        }
    }

    let size = window.inner_size();
    focus_bounds(size.width, size.height)
}

pub fn fullscreen_controls_bounds(window: &Window) -> Rect {
    let size = window.inner_size();
    let height = ((80.0 * window.scale_factor()).round() as u32)
        .min(size.height)
        .max(1);
    Rect {
        position: PhysicalPosition::new(0, size.height.saturating_sub(height) as i32).into(),
        size: PhysicalSize::new(size.width.max(1), height).into(),
    }
}

pub fn raise_fullscreen_controls(panel: &WebView) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::{
            Foundation::HWND,
            UI::WindowsAndMessaging::{
                HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
            },
        };
        let mut hwnd = HWND::default();
        if unsafe { panel.controller().ParentWindow(&mut hwnd) }.is_ok() {
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = panel;
}

pub fn fullscreen_action(view: &WebView, message: &str) {
    let (action, value) = if let Some(value) = message.strip_prefix("seek:") {
        let Ok(value) = value.parse::<u32>() else {
            return;
        };
        ("seek", value.min(1000) as f64)
    } else if let Some(value) = message.strip_prefix("speed:") {
        let Ok(value) = value.parse::<f64>() else {
            return;
        };
        if ![0.5, 0.75, 1.0, 1.25, 1.5, 2.0].contains(&value) {
            return;
        }
        ("speed", value)
    } else if let Some(action) = message.strip_prefix("action:") {
        if ![
            "play", "mute", "captions", "settings", "cinema", "cast", "exit",
        ]
        .contains(&action)
        {
            return;
        }
        (action, 0.0)
    } else {
        return;
    };
    if action == "exit" {
        let _ = view.evaluate_script(
            "if (document.fullscreenElement) document.exitFullscreen().catch(() => {});",
        );
    } else {
        let _ = view.evaluate_script(&format!(
            "window.__elitePlayer?.action('{action}',{value});"
        ));
    }
}

#[cfg(target_os = "windows")]
static TAB_PANEL_TOGGLE_KEY_HELD: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn native_panel_shortcut_value() -> &'static str {
    #[cfg(target_os = "windows")]
    { "true" }
    #[cfg(not(target_os = "windows"))]
    { "false" }
}

#[cfg(target_os = "windows")]
fn install_tab_panel_accelerator(view: &WebView, proxy: EventLoopProxy<UserEvent>) {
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
            localized_html(include_str!("browser_ui.html"))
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

pub fn create_page(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    tab_id: usize,
    address: &str,
    bounds: Rect,
) -> wry::Result<WebView> {
    let title_proxy = proxy.clone();
    let load_proxy = proxy.clone();
    let navigation_proxy = proxy.clone();
    let popup_proxy = proxy.clone();
    #[cfg(target_os = "windows")]
    let fullscreen_proxy = proxy.clone();
    #[cfg(target_os = "windows")]
    let escape_proxy = proxy.clone();
    let shortcut_token = format!(
        "elite-{}-{}-{}",
        std::process::id(),
        tab_id,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let shortcut_script = shortcut_script(&shortcut_token);
    let shortcut_proxy = proxy;
    let page = WebViewBuilder::new()
        .with_bounds(bounds)
        .with_visible(false)
        .with_transparent(address == SETTINGS_ADDRESS)
        .with_background_color(if address == SETTINGS_ADDRESS {
            (17, 17, 17, 0)
        } else if address == NEW_TAB_ADDRESS
            && crate::state::preferences().theme == crate::state::Theme::Light
        {
            (237, 240, 243, 255)
        } else {
            (17, 17, 17, 255)
        });
    let is_new_tab = address == NEW_TAB_ADDRESS;
    let page = if address == HISTORY_ADDRESS {
        page.with_html(
            localized_html(include_str!("history_page.html"))
                .replace("__ELITE_TOKEN__", &shortcut_token)
                .replace(
                    "__SAVE_HISTORY__",
                    if crate::state::preferences().save_history {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__HISTORY_DATA__",
                    &crate::history::encoded(&crate::history::load()),
                ),
        )
    } else if address == SETTINGS_ADDRESS {
        let prefs = crate::state::preferences();
        page.with_html(
            localized_html(include_str!("settings.html"))
                .replace("__ELITE_TOKEN__", &shortcut_token)
                .replace(
                    "__CLOSE_SHORTCUT__",
                    if prefs.close_all_shortcut {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__CUSTOMIZE_TOOLBAR__",
                    if prefs.customize_toolbar {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__SAVE_HISTORY__",
                    if prefs.save_history { "true" } else { "false" },
                )
                .replace(
                    "__HISTORY_DATA__",
                    &crate::history::encoded(&crate::history::load()),
                )
                .replace(
                    "__FOCUS_TUNNEL__",
                    if prefs.focus_tunnel { "true" } else { "false" },
                )
                .replace(
                    "__GESTURE_NAVIGATION__",
                    if prefs.gesture_navigation {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__SHOW_ADD__",
                    if prefs.show_add { "true" } else { "false" },
                ),
        )
    } else if is_new_tab {
        static BACKGROUND: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let background = BACKGROUND
            .get_or_init(|| crate::shortcuts::base64(include_bytes!("../assets/bg1.jpeg")));
        let shortcuts = crate::shortcuts::base64(crate::shortcuts::load().as_bytes());
        page.with_html(
            localized_html(include_str!("newtab.html"))
                .replace("__ELITE_TOKEN__", &shortcut_token)
                .replace("__BACKGROUND__", background)
                .replace(
                    "__SHOW_ADD__",
                    if crate::state::preferences().show_add {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace("__SHORTCUTS__", &shortcuts),
        )
    } else {
        page.with_url(address)
    };
    let view = page
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, wry::PageLoadEvent::Finished) && crate::history::valid_url(&url) {
                let _ = load_proxy.send_event(UserEvent::PageLoadFinished(tab_id));
            }
        })
        .with_initialization_script(&shortcut_script)
        .with_ipc_handler(move |request| {
            let Some(action) = request.body().strip_prefix(&format!("{shortcut_token}|")) else {
                return;
            };
            if let Some(theme) = action
                .strip_prefix("theme:")
                .and_then(crate::state::Theme::parse)
            {
                let _ = shortcut_proxy.send_event(UserEvent::SetTheme(theme));
                return;
            }
            if let Some(value) = action.strip_prefix("save-history:") {
                let _ = shortcut_proxy.send_event(UserEvent::SetSaveHistory(value == "1"));
                return;
            }
            if action == "clear-history" {
                let _ = shortcut_proxy.send_event(UserEvent::ClearHistory(tab_id));
                return;
            }
            if let Some(value) = action.strip_prefix("delete-history:") {
                if let Some((visited, url)) = value.split_once(':')
                    && let Ok(visited) = visited.parse::<u64>()
                    && let Some(url) = crate::history::decode(url)
                    && crate::history::valid_url(&url)
                {
                    let _ = shortcut_proxy.send_event(UserEvent::DeleteHistory {
                        tab_id,
                        url,
                        visited,
                    });
                }
                return;
            }
            if action == "open-history-page" {
                let _ = shortcut_proxy.send_event(UserEvent::OpenHistoryPage);
                return;
            }
            if let Some(index) = action
                .strip_prefix("open-history:")
                .and_then(|s| s.parse().ok())
            {
                let _ = shortcut_proxy.send_event(UserEvent::OpenHistory(index));
                return;
            }
            if let Some(value) = action.strip_prefix("discard:") {
                if value == "0" || value == "1" {
                    let _ = shortcut_proxy
                        .send_event(UserEvent::PageDiscardEligibility(tab_id, value == "1"));
                }
                return;
            }
            if action == "internal-interaction" && is_new_tab {
                let _ = shortcut_proxy.send_event(UserEvent::InternalTabInteracted(tab_id));
                return;
            }
            if let Some(value) = action.strip_prefix("save-shortcuts:") {
                if is_new_tab {
                    let _ =
                        shortcut_proxy.send_event(UserEvent::ShortcutsChanged(value.to_owned()));
                }
                return;
            }
            let event = if let Some(mode) = action
                .strip_prefix("tab-mode:")
                .and_then(crate::state::TabMode::parse)
            {
                Some(UserEvent::SetTabMode(mode))
            } else if let Some(language) = action
                .strip_prefix("language:")
                .and_then(crate::state::Language::parse)
            {
                Some(UserEvent::SetLanguage(language))
            } else if let Some(value) = action.strip_prefix("show-add:") {
                Some(UserEvent::SetShowAdd(value == "1"))
            } else if let Some(value) = action.strip_prefix("close-all-setting:") {
                Some(UserEvent::SetCloseAllShortcut(value == "1"))
            } else if let Some(value) = action.strip_prefix("customize-toolbar:") {
                Some(UserEvent::SetToolbarCustomization(value == "1"))
            } else if let Some(address) = action
                .strip_prefix("background-tab:")
                .filter(|s| crate::history::valid_url(s))
            {
                Some(UserEvent::NewBackgroundTab(address.to_owned()))
            } else if let Some(value) = action.strip_prefix("focus-setting:") {
                Some(UserEvent::SetFocusTunnel(value == "1"))
            } else if let Some(value) = action.strip_prefix("gesture-setting:") {
                Some(UserEvent::SetGestureNavigation(value == "1"))
            } else if action == "focus-tunnel" {
                Some(UserEvent::ToggleFocusTunnel)
            } else if action == "panel-toggle" {
                Some(UserEvent::TabPanelToggle)
            } else if action == "fullscreen-exit" {
                Some(UserEvent::FullscreenControl("action:exit".to_owned()))
            } else if action == "fullscreen-activity" {
                Some(UserEvent::FullscreenActivity)
            } else if action == "navigation-options-ready" {
                Some(UserEvent::NavigationOptionsReady { tab_id })
            } else if action == "close-panel" {
                Some(UserEvent::CloseSettingsPanel)
            } else if action == "clear-browsing-data" {
                Some(UserEvent::ClearBrowsingData { tab_id })
            } else if let Some(icon) = action.strip_prefix("icon:") {
                if icon.starts_with("https://")
                    || icon.starts_with("http://")
                    || icon.starts_with("data:image/")
                {
                    Some(UserEvent::IconChanged {
                        tab_id,
                        icon: icon.to_owned(),
                    })
                } else {
                    None
                }
            } else if let Some(address) = action.strip_prefix("location:") {
                if address.starts_with("https://") || address.starts_with("http://") {
                    Some(UserEvent::AddressChanged {
                        tab_id,
                        address: address.to_owned(),
                    })
                } else {
                    None
                }
            } else if let Some(address) = action.strip_prefix("navigate:") {
                Some(UserEvent::Navigate(resolve_address(address)))
            } else if let Some((bytes, limit)) = action.strip_prefix("memory:").and_then(|value| {
                let (used, limit) = value.split_once(':').unwrap_or((value, ""));
                Some((used.parse::<u64>().ok()?, limit.parse::<u64>().ok()))
            }) {
                Some(UserEvent::MemoryUpdate {
                    tab_id,
                    bytes,
                    limit,
                })
            } else {
                match action {
                    "focus" => Some(UserEvent::FocusAddress),
                    "new" => Some(UserEvent::NewTab(NEW_TAB_ADDRESS.to_owned())),
                    "close" => Some(UserEvent::CloseTab(usize::MAX)),
                    "close-all" => {
                        Some(UserEvent::CloseAllTabs)
                    }
                    "panel-toggle" => Some(UserEvent::TabPanelToggle),
                    "back" => Some(UserEvent::Back),
                    "forward" => Some(UserEvent::Forward),
                    "reload" => Some(UserEvent::Reload),
                    "ready" => Some(UserEvent::PageReady { tab_id }),
                    "next" => Some(UserEvent::SwitchRelative(1)),
                    "previous" => Some(UserEvent::SwitchRelative(-1)),
                    "last" => Some(UserEvent::SwitchLastTab),
                    value => value
                        .strip_prefix("tab:")
                        .and_then(|index| index.parse::<usize>().ok())
                        .map(|index| UserEvent::SwitchTab(index.saturating_sub(1))),
                }
            };
            if let Some(event) = event {
                let _ = shortcut_proxy.send_event(event);
            }
        })
        .with_navigation_handler(move |address| {
            if address.starts_with("https://") || address.starts_with("http://") {
                let _ = navigation_proxy.send_event(UserEvent::NavigationStarted {
                    tab_id,
                    address: address.to_owned(),
                });
            }
            true
        })
        .with_new_window_req_handler(move |address| {
            if address.starts_with("https://") || address.starts_with("http://") {
                let _ = popup_proxy.send_event(UserEvent::NewBackgroundTab(address));
            }
            false
        })
        .with_document_title_changed_handler({
            move |title| {
                let _ = title_proxy.send_event(UserEvent::TitleChanged { tab_id, title });
            }
        })
        .build_as_child(window)?;
    #[cfg(target_os = "windows")]
    {
        let escape_handler =
            AcceleratorKeyPressedEventHandler::create(Box::new(move |controller, args| {
                if let (Some(controller), Some(args)) = (controller, args) {
                    let mut key = 0;
                    let mut fullscreen = windows::Win32::Foundation::BOOL(0);
                    if unsafe { args.VirtualKey(&mut key) }.is_ok() && key == 0x1B {
                        if let Ok(core) = unsafe { controller.CoreWebView2() } {
                            if unsafe { core.ContainsFullScreenElement(&mut fullscreen) }.is_ok()
                                && fullscreen.as_bool()
                            {
                                let _ = unsafe { args.SetHandled(true) };
                                let _ = escape_proxy.send_event(UserEvent::FullscreenControl(
                                    "action:exit".to_owned(),
                                ));
                            }
                        }
                    }
                }
                Ok(())
            }));
        let mut escape_token = Default::default();
        let _ = unsafe {
            view.controller()
                .add_AcceleratorKeyPressed(&escape_handler, &mut escape_token)
        };
        if let Ok(core) = unsafe { view.controller().CoreWebView2() } {
            let handler =
                ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(core) = sender {
                        let mut contains = windows::Win32::Foundation::BOOL(0);
                        if unsafe { core.ContainsFullScreenElement(&mut contains) }.is_ok() {
                            let _ = fullscreen_proxy.send_event(UserEvent::PageFullscreen {
                                tab_id,
                                enabled: contains.as_bool(),
                            });
                        }
                    }
                    Ok(())
                }));
            let mut token = Default::default();
            let _ = unsafe { core.add_ContainsFullScreenElementChanged(&handler, &mut token) };
        }
    }
    Ok(view)
}

fn shortcut_script(token: &str) -> String {
    let preferences = crate::state::preferences();
    let link_menu =
        include_str!("link_menu.js").replace("__LANGUAGE__", preferences.language.code());
    let focus_enabled = preferences.focus_tunnel;
    let gesture_enabled = preferences.gesture_navigation;
    let close_shortcut = preferences.close_all_shortcut;
    let floating_tabs = preferences.tab_mode == crate::state::TabMode::Floating;
    format!(
        r#"(() => {{
  if (window.top !== window) return;
  const token = '{token}';
  window.__eliteFullscreenActivity = () => {{
    if (window.ipc) window.ipc.postMessage(token + '|fullscreen-activity');
  }};
  let focusEnabled = {focus_enabled}, gestureEnabled = {gesture_enabled}, floatingTabs = {floating_tabs};
  let closeShortcut = {close_shortcut};
  window.__eliteSetTabMode = mode => {{ floatingTabs = mode === 'floating'; }};
  window.__eliteSetCloseAllShortcut = value => {{ closeShortcut = !!value; }};
  window.__eliteSetNavigationOptions = (focus, gesture) => {{
    focusEnabled = !!focus; gestureEnabled = !!gesture;
  }};
  const reportMemory = () => {{
    const bytes = window.performance && performance.memory && performance.memory.usedJSHeapSize;
    const limit = window.performance && performance.memory && performance.memory.jsHeapSizeLimit;
    if (Number.isFinite(bytes) && window.ipc) window.ipc.postMessage(token + '|memory:' + Math.round(bytes) + ':' + (Number.isFinite(limit) ? Math.round(limit) : ''));
  }};
  window.__eliteReportMemory = reportMemory;
  let discardReported = false, interacted = false, mediaObserver = null;
  const reportDiscard = eligible => {{
    if (window.ipc) window.ipc.postMessage(token + '|discard:' + (eligible ? '1' : '0'));
  }};
  const protectPage = event => {{
    if (!event.isTrusted && event.type !== 'play') return;
    interacted = true;
    for (const type of protectionEvents) window.removeEventListener(type, protectPage, true);
    if (discardReported) {{
      reportDiscard(false); discardReported = false;
      mediaObserver?.disconnect(); mediaObserver = null;
    }}
  }};
  const protectionEvents = ['pointerdown', 'keydown', 'wheel', 'input', 'play'];
  for (const type of protectionEvents)
    window.addEventListener(type, protectPage, {{ capture: true, passive: true }});
  const initializeDiscardTracking = () => {{
    if (!/^https?:$/.test(location.protocol)) return;
    const protectedSelector = 'video, audio, iframe, object, embed, [contenteditable=true]';
    const eligible = !interacted && !document.querySelector(protectedSelector);
    reportDiscard(eligible);
    discardReported = eligible;
    if (!eligible) for (const type of protectionEvents) window.removeEventListener(type, protectPage, true);
    if (eligible) {{
      mediaObserver = new MutationObserver(records => {{
        for (const record of records) for (const node of record.addedNodes) {{
          if (node.nodeType === 1 && (node.matches(protectedSelector) || node.querySelector(protectedSelector))) {{
            protectPage({{ isTrusted: true, type: 'content' }}); return;
          }}
        }}
      }});
      mediaObserver.observe(document.documentElement, {{ childList: true, subtree: true }});
    }}
  }};
  if (document.readyState === 'loading')
    window.addEventListener('DOMContentLoaded', initializeDiscardTracking, {{ once: true }});
  else initializeDiscardTracking();
  setTimeout(reportMemory, 700);
  let lastLocation = '';
  let lastIcon = '';
  const reportIcon = () => {{
    if (window.top !== window || !window.ipc) return;
    const links = document.querySelectorAll('link[rel~="icon"]');
    const icon = links.length ? links[links.length - 1].href : '';
    if (icon && icon !== lastIcon) {{
      lastIcon = icon;
      window.ipc.postMessage(token + '|icon:' + icon);
    }}
  }};
  const reportLocation = () => {{
    const locationValue = window.location.href;
    if (window.top !== window || !/^https?:/.test(locationValue) || locationValue === lastLocation || !window.ipc) return;
    lastLocation = locationValue;
    window.ipc.postMessage(token + '|location:' + locationValue);
    reportIcon();
  }};
  if (window.navigation) window.navigation.addEventListener('currententrychange', reportLocation);
  else {{
    for (const method of ['pushState', 'replaceState']) {{
      const original = history[method];
      history[method] = function(...args) {{
        const result = original.apply(this, args);
        reportLocation();
        return result;
      }};
    }}
  }}
  window.addEventListener('popstate', reportLocation);
  window.addEventListener('hashchange', reportLocation);
  window.addEventListener('DOMContentLoaded', reportLocation);
  window.addEventListener('DOMContentLoaded', reportIcon);
  window.addEventListener('DOMContentLoaded', () => {{
    if (window.ipc) window.ipc.postMessage(token + '|navigation-options-ready');
  }});
  reportLocation();
  const sideButton = event => event.button === 3 || event.button === 4;
  window.addEventListener('mousedown', event => {{
    if (event.isTrusted && sideButton(event)) {{ event.preventDefault(); event.stopImmediatePropagation(); }}
  }}, true);
  window.addEventListener('mouseup', event => {{
    if (!event.isTrusted || !sideButton(event)) return;
    event.preventDefault(); event.stopImmediatePropagation();
    if (gestureEnabled && window.ipc) window.ipc.postMessage(token + '|' + (event.button === 3 ? 'back' : 'forward'));
  }}, true);
  window.addEventListener('auxclick', event => {{
    if (sideButton(event)) {{ event.preventDefault(); event.stopImmediatePropagation(); }}
  }}, true);
  window.addEventListener('keydown', event => {{
    if (!event.isTrusted || !window.ipc) return;
    const key = event.key.toLowerCase();
    if (key === 'escape' && document.fullscreenElement) {{
      window.ipc.postMessage(token + '|fullscreen-exit');
      return;
    }}
    let action = '';
    const editing = event.target && (event.target.isContentEditable || event.target.closest?.('input, textarea, select'));
    if (closeShortcut && event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey && !editing && key === 'd') {{
      if (event.repeat) {{ event.preventDefault(); return; }}
      action = 'close-all';
    }} else if (focusEnabled && event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey && !editing && (key === 'f' || key === 'l') && (location.protocol === 'https:' || location.protocol === 'http:')) {{
      action = 'focus-tunnel';
    }} else if (floatingTabs && event.ctrlKey && !event.shiftKey && !event.altKey && !event.metaKey && !editing && key === 'y') {{
      action = 'panel-toggle';
    }} else if (event.ctrlKey && !event.altKey && !event.metaKey) {{
      if (key === 'l') action = 'focus';
      else if (key === 't') action = 'new';
      else if (key === 'w') action = 'close';
      else if (key === 'r') action = 'reload';
      else if (key === 'tab') action = event.shiftKey ? 'previous' : 'next';
      else if (/^[1-8]$/.test(key)) action = 'tab:' + key;
      else if (key === '9') action = 'last';
    }} else if (event.altKey && key === 'arrowleft') action = 'back';
    else if (event.altKey && key === 'arrowright') action = 'forward';
    if (action) {{
      event.preventDefault();
      event.stopImmediatePropagation();
      window.ipc.postMessage(token + '|' + action);
    }}
  }}, true);
  {link_menu}
}})();"#
    )
}

pub fn run_page_action(view: &WebView, action: &str) {
    let script = match action {
        "back" => "history.back()",
        "forward" => "history.forward()",
        "reload" => "location.reload()",
        _ => return,
    };
    let _ = view.evaluate_script(script);
}

pub fn clear_browsing_data(view: &WebView, tab_id: usize, proxy: EventLoopProxy<UserEvent>) {
    clear_profile_data(view, tab_id, proxy, true);
}

pub fn clear_browser_history(view: &WebView, tab_id: usize, proxy: EventLoopProxy<UserEvent>) {
    clear_profile_data(view, tab_id, proxy, false);
}

fn clear_profile_data(view: &WebView, tab_id: usize, proxy: EventLoopProxy<UserEvent>, all: bool) {
    #[cfg(target_os = "windows")]
    {
        let start = || -> windows::core::Result<()> {
            let core = unsafe { view.controller().CoreWebView2()? };
            let core = core.cast::<ICoreWebView2_13>()?;
            let profile = unsafe { core.Profile()? }.cast::<ICoreWebView2Profile2>()?;
            let callback_proxy = proxy.clone();
            let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
                if let Err(error) = &result {
                    eprintln!("Could not clear WebView2 profile data: {error}");
                }
                let _ = callback_proxy.send_event(UserEvent::BrowsingDataCleared {
                    tab_id,
                    success: result.is_ok(),
                    all,
                });
                Ok(())
            }));
            if all {
                unsafe { profile.ClearBrowsingDataAll(&handler) }
            } else {
                unsafe {
                    profile.ClearBrowsingData(
                        COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
                        &handler,
                    )
                }
            }
        };
        if let Err(error) = start() {
            eprintln!("Could not start clearing WebView2 profile data: {error}");
            let _ = proxy.send_event(UserEvent::BrowsingDataCleared {
                tab_id,
                success: false,
                all,
            });
        }
    }
}

pub fn clear_history_since(view: &WebView, since: f64) {
    #[cfg(target_os = "windows")]
    {
        let clear = || -> windows::core::Result<()> {
            let core = unsafe { view.controller().CoreWebView2()? }.cast::<ICoreWebView2_13>()?;
            let profile = unsafe { core.Profile()? }.cast::<ICoreWebView2Profile2>()?;
            let handler = ClearBrowsingDataCompletedHandler::create(Box::new(|result| {
                if let Err(error) = result {
                    eprintln!("Could not clear unrecorded history: {error}");
                }
                Ok(())
            }));
            let end = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64()
                + 1.0;
            unsafe {
                profile.ClearBrowsingDataInTimeRange(
                    COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
                    since,
                    end,
                    &handler,
                )
            }
        };
        if let Err(error) = clear() {
            eprintln!("Could not clear unrecorded history: {error}");
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (view, since);
}

pub fn background_running_page(view: &WebView) {
    let _ = view.set_visible(false);
    #[cfg(target_os = "windows")]
    {
        let _ = view.set_memory_usage_level(MemoryUsageLevel::Low);
    }
}

pub fn normal_memory_target(view: &WebView) {
    #[cfg(target_os = "windows")]
    {
        let _ = view.set_memory_usage_level(MemoryUsageLevel::Normal);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = view;
}

pub fn suspend_page(view: &WebView) {
    let _ = view.evaluate_script(
        "window.__elitePausedMedia = Array.from(document.querySelectorAll('audio, video')).filter(media => !media.paused); window.__elitePausedMedia.forEach(media => media.pause());"
    );
    let _ = view.set_visible(false);
    #[cfg(target_os = "windows")]
    {
        let _ = view.set_memory_usage_level(MemoryUsageLevel::Low);
        let controller = view.controller();
        if let Ok(core) = unsafe { controller.CoreWebView2() } {
            if let Ok(core) = core.cast::<ICoreWebView2_3>() {
                let handler = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = unsafe { core.TrySuspend(&handler) };
            }
        }
    }
}

pub fn resume_page(view: &WebView) {
    #[cfg(target_os = "windows")]
    {
        let _ = view.set_memory_usage_level(MemoryUsageLevel::Normal);
        let controller = view.controller();
        if let Ok(core) = unsafe { controller.CoreWebView2() } {
            if let Ok(core) = core.cast::<ICoreWebView2_3>() {
                let _ = unsafe { core.Resume() };
            }
        }
    }
    let _ = view.evaluate_script(
        "if (window.__elitePausedMedia) { window.__elitePausedMedia.forEach(media => { if (media.isConnected) media.play().catch(() => {}); }); delete window.__elitePausedMedia; }"
    );
}

pub fn request_page_memory_footprint(
    view: &WebView,
    tab_id: usize,
    proxy: EventLoopProxy<UserEvent>,
) {
    #[cfg(target_os = "windows")]
    {
        let controller = view.controller();
        let Ok(core) = (unsafe { controller.CoreWebView2() }) else {
            return;
        };
        let Ok(core_with_environment) = core.cast::<ICoreWebView2_2>() else {
            return;
        };
        let Ok(environment) = (unsafe { core_with_environment.Environment() }) else {
            return;
        };
        let Ok(environment) = environment.cast::<ICoreWebView2Environment13>() else {
            return;
        };

        let mut source = windows::core::PWSTR::null();
        if unsafe { core.Source(&mut source) }.is_err() {
            return;
        }
        let source = CoTaskMemPWSTR::from(source).to_string();
        let handler =
            GetProcessExtendedInfosCompletedHandler::create(Box::new(move |_, process_infos| {
                let Some(process_infos) = process_infos else {
                    return Ok(());
                };
                let mut count = 0;
                if unsafe { process_infos.Count(&mut count) }.is_err() {
                    return Ok(());
                }
                for index in 0..count {
                    let Ok(process) = (unsafe { process_infos.GetValueAtIndex(index) }) else {
                        continue;
                    };
                    let Ok(info) = (unsafe { process.ProcessInfo() }) else {
                        continue;
                    };
                    let mut process_id = 0;
                    if unsafe { info.ProcessId(&mut process_id) }.is_err() {
                        continue;
                    }
                    let Ok(frames) = (unsafe { process.AssociatedFrameInfos() }) else {
                        continue;
                    };
                    let Ok(iterator) = (unsafe { frames.GetIterator() }) else {
                        continue;
                    };
                    let mut contains_page = false;
                    loop {
                        let mut has_current = windows::Win32::Foundation::BOOL(0);
                        if unsafe { iterator.HasCurrent(&mut has_current) }.is_err()
                            || !has_current.as_bool()
                        {
                            break;
                        }
                        let Ok(frame) = (unsafe { iterator.GetCurrent() }) else {
                            break;
                        };
                        let mut frame_source = windows::core::PWSTR::null();
                        if unsafe { frame.Source(&mut frame_source) }.is_ok()
                            && CoTaskMemPWSTR::from(frame_source).to_string() == source
                        {
                            contains_page = true;
                            break;
                        }
                        let mut has_next = windows::Win32::Foundation::BOOL(0);
                        if unsafe { iterator.MoveNext(&mut has_next) }.is_err() {
                            break;
                        }
                    }
                    if contains_page {
                        if let Some(bytes) = process_private_usage(process_id as u32) {
                            let _ =
                                proxy.send_event(UserEvent::ProcessMemoryUpdate { tab_id, bytes });
                        }
                        break;
                    }
                }
                Ok(())
            }));
        let _ = unsafe { environment.GetProcessExtendedInfos(&handler) };
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (view, tab_id, proxy);
}

pub fn process_ids(view: &WebView) -> Option<Vec<u32>> {
    #[cfg(target_os = "windows")]
    {
        let core = unsafe { view.controller().CoreWebView2() }.ok()?;
        let core = core.cast::<ICoreWebView2_2>().ok()?;
        let environment = unsafe { core.Environment() }.ok()?;
        let environment = environment.cast::<ICoreWebView2Environment8>().ok()?;
        let processes = unsafe { environment.GetProcessInfos() }.ok()?;
        let mut count = 0;
        unsafe { processes.Count(&mut count) }.ok()?;
        let mut ids = vec![std::process::id()];
        for index in 0..count {
            if let Ok(process) = unsafe { processes.GetValueAtIndex(index) } {
                let mut id = 0;
                if unsafe { process.ProcessId(&mut id) }.is_ok() && id > 0 {
                    ids.push(id as u32);
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        Some(ids)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = view;
        None
    }
}

#[cfg(target_os = "windows")]
fn process_private_usage(process_id: u32) -> Option<u64> {
    let process = unsafe {
        OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_VM_READ,
            false,
            process_id,
        )
    }
    .ok()?;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    let result = unsafe {
        GetProcessMemoryInfo(
            process,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    };
    let _ = unsafe { CloseHandle(process) };
    result.ok().map(|_| counters.PrivateUsage as u64)
}
