use super::toolbar::toolbar_height;
use super::{DownloadInfo, UserEvent};
use tao::{event_loop::EventLoopProxy, window::Window};
#[cfg(target_os = "windows")]
use webview2_com::{
    BytesReceivedChangedEventHandler, CoTaskMemPWSTR, DownloadStartingEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED, ICoreWebView2_4, ICoreWebView2DownloadOperation,
    },
    StateChangedEventHandler,
};
#[cfg(target_os = "windows")]
use windows::{
    Win32::Foundation::BOOL,
    core::{Interface, PWSTR},
};
#[cfg(target_os = "windows")]
use wry::WebViewExtWindows;
use wry::{
    Rect, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};

pub fn download_panel_bounds(width: u32, height: u32) -> Rect {
    let panel_width = 420.min(width.saturating_sub(16)).max(1);
    let panel_height = 450.min(height.saturating_sub(toolbar_height() + 8)).max(1);
    Rect {
        position: LogicalPosition::new(width.saturating_sub(panel_width + 8), toolbar_height())
            .into(),
        size: LogicalSize::new(panel_width, panel_height).into(),
    }
}

pub fn create_download_panel(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    width: u32,
    height: u32,
    initial_script: &str,
) -> wry::Result<WebView> {
    let html = include_str!("../../ui/downloads_panel.html")
        .replace("__LANG__", crate::state::preferences().language.code())
        .replace("__INITIAL_DOWNLOADS__", initial_script);
    let ready_proxy = proxy.clone();
    WebViewBuilder::new()
        .with_bounds(download_panel_bounds(width, height))
        .with_focused(false)
        .with_html(html)
        .with_on_page_load_handler(move |event, _| {
            if matches!(event, wry::PageLoadEvent::Finished) {
                let _ = ready_proxy.send_event(UserEvent::DownloadsPanelReady);
            }
        })
        .with_ipc_handler(move |request| {
            let message = request.body();
            let event = if message == "close" {
                Some(UserEvent::ToggleDownloads)
            } else if message == "clear-finished" {
                Some(UserEvent::ClearFinishedDownloads)
            } else if let Some(id) = message.strip_prefix("cancel:").and_then(|v| v.parse().ok()) {
                Some(UserEvent::CancelDownload(id))
            } else {
                message
                    .strip_prefix("show-folder:")
                    .and_then(|v| v.parse().ok())
                    .map(UserEvent::ShowDownloadFolder)
            };
            if let Some(event) = event {
                let _ = proxy.send_event(event);
            }
        })
        .build_as_child(window)
}

pub fn open_download_folder(path: &str) {
    #[cfg(target_os = "windows")]
    if !path.is_empty() {
        let _ = std::process::Command::new("explorer.exe")
            .arg(format!("/select,{path}"))
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    let _ = path;
}

#[cfg(target_os = "windows")]
thread_local! {
    static DOWNLOAD_OPERATIONS: std::cell::RefCell<std::collections::HashMap<u64, ActiveDownload>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

#[cfg(target_os = "windows")]
struct ActiveDownload {
    operation: ICoreWebView2DownloadOperation,
    name: String,
    path: String,
    url: String,
}

#[cfg(target_os = "windows")]
static NEXT_DOWNLOAD_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[cfg(target_os = "windows")]
fn take_download_string(read: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut value = PWSTR::null();
    if read(&mut value).is_err() || value.is_null() {
        return String::new();
    }
    CoTaskMemPWSTR::from(value).to_string()
}

#[cfg(target_os = "windows")]
fn download_snapshot(
    id: u64,
    operation: &ICoreWebView2DownloadOperation,
    name: &str,
    path: &str,
    url: &str,
) -> DownloadInfo {
    let mut received = 0i64;
    let mut total = -1i64;
    let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
    let _ = unsafe { operation.BytesReceived(&mut received) };
    let _ = unsafe { operation.TotalBytesToReceive(&mut total) };
    let _ = unsafe { operation.State(&mut state) };
    let current_path = if path.is_empty() {
        take_download_string(|value| unsafe { operation.ResultFilePath(value) })
    } else {
        path.to_owned()
    };
    DownloadInfo {
        id,
        name: name.to_owned(),
        path: current_path,
        url: url.to_owned(),
        received: received.max(0) as u64,
        total: (total > 0).then_some(total as u64),
        state: if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
            2
        } else if state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
            1
        } else {
            0
        },
    }
}

#[cfg(target_os = "windows")]
fn send_download_update(
    proxy: &EventLoopProxy<UserEvent>,
    id: u64,
    operation: &ICoreWebView2DownloadOperation,
    name: &str,
    path: &str,
    url: &str,
) -> u8 {
    let info = download_snapshot(id, operation, name, path, url);
    let state = info.state;
    let _ = proxy.send_event(UserEvent::DownloadUpdated(info));
    state
}

#[cfg(target_os = "windows")]
pub(super) fn install_download_handler(view: &WebView, proxy: EventLoopProxy<UserEvent>) {
    let Ok(core) = (unsafe { view.controller().CoreWebView2() }) else {
        return;
    };
    let Ok(core) = core.cast::<ICoreWebView2_4>() else {
        return;
    };
    let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let Ok(operation) = (unsafe { args.DownloadOperation() }) else {
            return Ok(());
        };
        let id = NEXT_DOWNLOAD_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let url = take_download_string(|value| unsafe { operation.Uri(value) });
        let path = take_download_string(|value| unsafe { operation.ResultFilePath(value) });
        let disposition =
            take_download_string(|value| unsafe { operation.ContentDisposition(value) });
        let path_name = std::path::Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let header_name = disposition
            .split(';')
            .find_map(|part| part.trim().strip_prefix("filename=").map(str::trim))
            .map(|name| name.trim_matches('"').to_owned())
            .unwrap_or_default();
        let url_name = url
            .split('?')
            .next()
            .unwrap_or(&url)
            .rsplit('/')
            .next()
            .unwrap_or("");
        let name = if !path_name.is_empty() {
            path_name
        } else if !header_name.is_empty() {
            header_name
        } else if !url_name.is_empty() {
            url_name.to_owned()
        } else {
            "İndirilen dosya".to_owned()
        };

        let _ = unsafe { args.SetHandled(BOOL(1)) };
        DOWNLOAD_OPERATIONS.with(|operations| {
            operations.borrow_mut().insert(
                id,
                ActiveDownload {
                    operation: operation.clone(),
                    name: name.clone(),
                    path: path.clone(),
                    url: url.clone(),
                },
            );
        });
        let _ = proxy.send_event(UserEvent::DownloadUpdated(download_snapshot(
            id, &operation, &name, &path, &url,
        )));

        let bytes_proxy = proxy.clone();
        let bytes_name = name.clone();
        let bytes_path = path.clone();
        let bytes_url = url.clone();
        let mut last_progress = std::time::Instant::now() - std::time::Duration::from_secs(1);
        let bytes_handler = BytesReceivedChangedEventHandler::create(Box::new(move |sender, _| {
            if last_progress.elapsed() < std::time::Duration::from_millis(200) {
                return Ok(());
            }
            last_progress = std::time::Instant::now();
            if let Some(operation) = sender {
                send_download_update(
                    &bytes_proxy,
                    id,
                    &operation,
                    &bytes_name,
                    &bytes_path,
                    &bytes_url,
                );
            }
            Ok(())
        }));
        let mut bytes_token = windows::Win32::System::WinRT::EventRegistrationToken::default();
        let _ = unsafe { operation.add_BytesReceivedChanged(&bytes_handler, &mut bytes_token) };

        let state_proxy = proxy.clone();
        let state_name = name.clone();
        let state_path = path.clone();
        let state_url = url.clone();
        let state_handler = StateChangedEventHandler::create(Box::new(move |sender, _| {
            if let Some(operation) = sender {
                let state = send_download_update(
                    &state_proxy,
                    id,
                    &operation,
                    &state_name,
                    &state_path,
                    &state_url,
                );
                if state != 0 {
                    DOWNLOAD_OPERATIONS.with(|operations| {
                        operations.borrow_mut().remove(&id);
                    });
                }
            }
            Ok(())
        }));
        let mut state_token = windows::Win32::System::WinRT::EventRegistrationToken::default();
        let _ = unsafe { operation.add_StateChanged(&state_handler, &mut state_token) };
        Ok(())
    }));
    let mut token = windows::Win32::System::WinRT::EventRegistrationToken::default();
    let _ = unsafe { core.add_DownloadStarting(&handler, &mut token) };
}

pub fn cancel_download(id: u64) {
    #[cfg(target_os = "windows")]
    DOWNLOAD_OPERATIONS.with(|operations| {
        if let Some(download) = operations.borrow().get(&id) {
            let _ = unsafe { download.operation.Cancel() };
        }
    });
    #[cfg(not(target_os = "windows"))]
    let _ = id;
}

pub fn poll_downloads() -> Vec<DownloadInfo> {
    #[cfg(target_os = "windows")]
    {
        return DOWNLOAD_OPERATIONS.with(|operations| {
            let mut operations = operations.borrow_mut();
            let mut updates = Vec::with_capacity(operations.len());
            let mut finished = Vec::new();
            for (&id, download) in operations.iter() {
                let info = download_snapshot(
                    id,
                    &download.operation,
                    &download.name,
                    &download.path,
                    &download.url,
                );
                if info.state != 0 {
                    finished.push(id);
                }
                updates.push(info);
            }
            for id in finished {
                operations.remove(&id);
            }
            updates
        });
    }
    #[cfg(not(target_os = "windows"))]
    Vec::new()
}

pub fn active_download_count() -> usize {
    #[cfg(target_os = "windows")]
    {
        return DOWNLOAD_OPERATIONS.with(|operations| operations.borrow().len());
    }
    #[cfg(not(target_os = "windows"))]
    0
}
