use super::toolbar::toolbar_height;
use tao::window::Window;
#[cfg(target_os = "windows")]
use wry::WebViewExtWindows;
use wry::{
    Rect, WebView,
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize},
};

static TAB_PANEL_COLLAPSED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn tab_panel_bounds(
    mode: crate::state::TabMode,
    width: u32,
    height: u32,
    collapsed: bool,
) -> Rect {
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
            let panel_width = TAB_PANEL_WIDTH
                .load(Ordering::Relaxed)
                .min(width.saturating_sub(20))
                .max(180.min(width.max(1)));
            let panel_height = TAB_PANEL_HEIGHT
                .load(Ordering::Relaxed)
                .min(height.saturating_sub(20))
                .max(140.min(height.max(1)));
            let x = TAB_PANEL_X
                .load(Ordering::Relaxed)
                .min(width.saturating_sub(panel_width));
            let y = TAB_PANEL_Y
                .load(Ordering::Relaxed)
                .min(height.saturating_sub(panel_height));
            Rect {
                position: LogicalPosition::new(x, y).into(),
                size: LogicalSize::new(panel_width, panel_height).into(),
            }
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
    TAB_PANEL_X.store(
        (x + dx)
            .max(0)
            .min(width.saturating_sub(panel_width) as i32) as u32,
        Ordering::Relaxed,
    );
    TAB_PANEL_Y.store(
        (y + dy)
            .max(0)
            .min(height.saturating_sub(panel_height) as i32) as u32,
        Ordering::Relaxed,
    );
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
        size: LogicalSize::new(
            width.saturating_sub(left).max(1),
            height.saturating_sub(toolbar_height()).max(1),
        )
        .into(),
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
