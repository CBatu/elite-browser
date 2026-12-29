use tao::window::Window;

#[cfg(target_os = "windows")]
static PRE_FULLSCREEN_EX_STYLE: std::sync::Mutex<Option<isize>> = std::sync::Mutex::new(None);

pub fn set_fullscreen_frame(window: &Window, fullscreen: bool) {
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        use windows::Win32::{
            Foundation::HWND,
            Graphics::Dwm::{
                DWMNCRP_DISABLED, DWMNCRP_USEWINDOWSTYLE, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT,
                DWMWA_COLOR_NONE, DWMWA_NCRENDERING_POLICY, DwmSetWindowAttribute,
            },
            UI::WindowsAndMessaging::{
                GWL_EXSTYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_EX_CLIENTEDGE,
                WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE, WS_EX_WINDOWEDGE,
            },
        };
        let hwnd: HWND = HWND(window.hwnd() as *mut std::ffi::c_void);
        let color = if fullscreen {
            DWMWA_COLOR_NONE
        } else {
            DWMWA_COLOR_DEFAULT
        };
        let policy = if fullscreen {
            DWMNCRP_DISABLED
        } else {
            DWMNCRP_USEWINDOWSTYLE
        };
        unsafe {
            if fullscreen {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                if let Ok(mut saved) = PRE_FULLSCREEN_EX_STYLE.lock() {
                    if saved.is_none() {
                        *saved = Some(style);
                    }
                }
                let edges = (WS_EX_WINDOWEDGE
                    | WS_EX_CLIENTEDGE
                    | WS_EX_DLGMODALFRAME
                    | WS_EX_STATICEDGE)
                    .0 as isize;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style & !edges);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            } else if let Ok(mut saved) = PRE_FULLSCREEN_EX_STYLE.lock()
                && let Some(style) = saved.take()
            {
                SetWindowLongPtrW(hwnd
                
                , GWL_EXSTYLE, style);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            // Older Windows versions may not support the border-color attribute.
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&color as *const u32).cast(),
                std::mem::size_of_val(&color) as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY,
                std::ptr::from_ref(&policy).cast(),
                std::mem::size_of_val(&policy) as u32,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (window, fullscreen);
}


