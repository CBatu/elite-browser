use super::UserEvent;
use tao::event_loop::EventLoopProxy;
#[cfg(target_os = "windows")]
use webview2_com::{
    CoTaskMemPWSTR, GetProcessExtendedInfosCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_2, ICoreWebView2_3, ICoreWebView2Environment8, ICoreWebView2Environment13,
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
use wry::WebView;
#[cfg(target_os = "windows")]
use wry::{MemoryUsageLevel, WebViewExtWindows};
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
