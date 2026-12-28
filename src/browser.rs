use tao::{event_loop::EventLoopProxy, window::Window};
#[cfg(target_os = "windows")]
use webview2_com::{
    CoTaskMemPWSTR, GetProcessExtendedInfosCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_2, ICoreWebView2_3, ICoreWebView2Environment13,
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
    },
    core::Interface,
};
#[cfg(target_os = "windows")]
use wry::{MemoryUsageLevel, WebViewExtWindows};
use wry::{
    Rect, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};

pub const NEW_TAB_ADDRESS: &str = "elite://newtab";

#[derive(Debug)]
pub enum UserEvent {
    Navigate(String),
    Back,
    Forward,
    Reload,
    NewTab(String),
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
    PageReady { tab_id: usize },
    MemoryUpdate { tab_id: usize, bytes: u64 },
    ProcessMemoryUpdate { tab_id: usize, bytes: u64 },
    AddressChanged { tab_id: usize, address: String },
    TitleChanged { tab_id: usize, title: String },
}

pub const TOOLBAR_HEIGHT: u32 = 94;

pub fn toolbar_bounds(width: u32) -> Rect {
    Rect {
        position: LogicalPosition::new(0, 0).into(),
        size: LogicalSize::new(width, TOOLBAR_HEIGHT).into(),
    }
}

pub fn page_bounds(width: u32, height: u32) -> Rect {
    Rect {
        position: LogicalPosition::new(0, TOOLBAR_HEIGHT).into(),
        size: LogicalSize::new(width, height.saturating_sub(TOOLBAR_HEIGHT).max(1)).into(),
    }
}

pub fn offscreen_page_bounds(width: u32, height: u32) -> Rect {
    Rect {
        position: LogicalPosition::new(width.saturating_add(32), TOOLBAR_HEIGHT).into(),
        size: LogicalSize::new(width, height.saturating_sub(TOOLBAR_HEIGHT).max(1)).into(),
    }
}

pub fn create_toolbar(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    bounds: Rect,
) -> wry::Result<WebView> {
    WebViewBuilder::new()
        .with_bounds(bounds)
        .with_html(include_str!("browser_ui.html"))
        .with_ipc_handler(move |request| {
            let message = request.body();
            let event = if let Some(address) = message.strip_prefix("navigate:") {
                Some(UserEvent::Navigate(resolve_address(address)))
            } else if message == "new" {
                Some(UserEvent::NewTab(NEW_TAB_ADDRESS.to_owned()))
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
        .build_as_child(window)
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
    let navigation_proxy = proxy.clone();
    let title_proxy = proxy.clone();
    let popup_proxy = proxy.clone();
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
        .with_background_color((18, 20, 27, 255));
    let page = if address == NEW_TAB_ADDRESS {
        page.with_html(include_str!("newtab.html").replace("__ELITE_TOKEN__", &shortcut_token))
    } else {
        page.with_url(address)
    };
    page.with_initialization_script(&shortcut_script)
        .with_ipc_handler(move |request| {
            let Some(action) = request.body().strip_prefix(&format!("{shortcut_token}|")) else {
                return;
            };
            let event = if let Some(address) = action.strip_prefix("navigate:") {
                Some(UserEvent::Navigate(resolve_address(address)))
            } else if let Some(bytes) = action
                .strip_prefix("memory:")
                .and_then(|value| value.parse::<u64>().ok())
            {
                Some(UserEvent::MemoryUpdate { tab_id, bytes })
            } else {
                match action {
                    "focus" => Some(UserEvent::FocusAddress),
                    "new" => Some(UserEvent::NewTab(NEW_TAB_ADDRESS.to_owned())),
                    "close" => Some(UserEvent::CloseTab(usize::MAX)),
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
            if !address.starts_with("data:text/html") {
                let _ = navigation_proxy.send_event(UserEvent::AddressChanged {
                    tab_id,
                    address: address.to_owned(),
                });
            }
            true
        })
        .with_new_window_req_handler(move |address| {
            if address.starts_with("https://") || address.starts_with("http://") {
                let _ = popup_proxy.send_event(UserEvent::NewTab(address));
            }
            false
        })
        .with_document_title_changed_handler({
            move |title| {
                let _ = title_proxy.send_event(UserEvent::TitleChanged { tab_id, title });
            }
        })
        .build_as_child(window)
}

fn shortcut_script(token: &str) -> String {
    format!(
        r#"(() => {{
  const token = '{token}';
  const reportMemory = () => {{
    const bytes = window.performance && performance.memory && performance.memory.usedJSHeapSize;
    if (Number.isFinite(bytes) && window.ipc) window.ipc.postMessage(token + '|memory:' + Math.round(bytes));
  }};
  setInterval(reportMemory, 2000);
  setTimeout(reportMemory, 700);
  window.addEventListener('keydown', event => {{
    if (!event.isTrusted || !window.ipc) return;
    const key = event.key.toLowerCase();
    let action = '';
    if (event.ctrlKey && !event.altKey && !event.metaKey) {{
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

pub fn suspend_page(view: &WebView) {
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
