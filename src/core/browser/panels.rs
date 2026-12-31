use super::layout::tab_panel_bounds;
use super::toolbar::{native_panel_shortcut_value, toolbar_height};
use super::{NEW_TAB_ADDRESS, UserEvent, localized_html};
use tao::{event_loop::EventLoopProxy, window::Window};
use wry::{
    Rect, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};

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
        .with_html(localized_html(include_str!(
            "../../ui/close_confirmation.html"
        )))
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

pub fn create_tab_panel(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    width: u32,
    height: u32,
) -> wry::Result<WebView> {
    let mode = crate::state::preferences().tab_mode;
    let prefs = crate::state::preferences();
    let html = localized_html(include_str!("../../ui/tab_panel.html"))
        .replace("__MODE__", mode.code())
        .replace(
            "__CLOSE_SHORTCUT__",
            if prefs.close_all_shortcut {
                "true"
            } else {
                "false"
            },
        )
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
            let event = if let Some(value) =
                message.strip_prefix("switch:").and_then(|v| v.parse().ok())
            {
                Some(UserEvent::SwitchTab(value))
            } else if let Some(value) = message.strip_prefix("close:").and_then(|v| v.parse().ok())
            {
                Some(UserEvent::CloseTab(value))
            } else if message == "new" {
                Some(UserEvent::NewTab(NEW_TAB_ADDRESS.to_owned()))
            } else if message == "close-all" {
                Some(UserEvent::CloseAllTabs)
            } else if message == "panel-ready" {
                Some(UserEvent::ToolbarReady)
            } else if message == "panel-collapse" {
                Some(UserEvent::TabPanelCollapse)
            } else if message == "panel-toggle" {
                Some(UserEvent::TabPanelToggle)
            } else if let Some(value) = message
                .strip_prefix("panel-context:open:")
                .and_then(|v| v.parse().ok())
            {
                Some(UserEvent::TabPanelContext(Some(value)))
            } else if message == "panel-context:close" {
                Some(UserEvent::TabPanelContext(None))
            } else if message == "minimize" {
                Some(UserEvent::MinimizeWindow)
            } else if message == "maximize" {
                Some(UserEvent::ToggleMaximizeWindow)
            } else if message == "window-close" {
                Some(UserEvent::CloseWindow)
            } else if let Some(value) = message.strip_prefix("panel-move:") {
                let mut parts = value.split(':');
                match (
                    parts.next().and_then(|v| v.parse().ok()),
                    parts.next().and_then(|v| v.parse().ok()),
                ) {
                    (Some(x), Some(y)) => Some(UserEvent::TabPanelMove(x, y)),
                    _ => None,
                }
            } else {
                None
            };
            let event = event.or_else(|| {
                message.strip_prefix("panel-resize:").and_then(|value| {
                    let mut parts = value.split(':');
                    let edge = parts.next()?.to_owned();
                    let dx = parts.next()?.parse().ok()?;
                    let dy = parts.next()?.parse().ok()?;
                    Some(UserEvent::TabPanelResize(edge, dx, dy))
                })
            });
            if let Some(event) = event {
                let _ = proxy.send_event(event);
            }
        })
        .build_as_child(window)?;
    #[cfg(target_os = "windows")]
    super::toolbar::install_tab_panel_accelerator(&view, accelerator_proxy);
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
    let html = localized_html(include_str!("../../ui/resource_panel.html"))
        .replace("__INITIAL_RESOURCES__", initial_script);
    WebViewBuilder::new()
        .with_bounds(resource_panel_bounds(width))
        .with_focused(false)
        .with_background_color((23, 23, 23, 255))
        .with_html(html)
        .build_as_child(window)
}
