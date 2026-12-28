use std::time::{Duration, Instant};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Window, WindowBuilder},
};
use wry::WebView;

use crate::browser::{self, UserEvent};

struct Tab {
    id: usize,
    title: String,
    address: String,
    sleep_when_inactive: bool,
    sleep_pending: bool,
    suspended: bool,
    created_at: Instant,
    ready_logged: bool,
    memory_bytes: Option<u64>,
    process_memory_bytes: Option<u64>,
    process_memory_requested_at: Option<Instant>,
    view: WebView,
}

const SLEEP_DELAY: Duration = Duration::from_secs(30);

pub fn run() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Elite Browser")
        .with_decorations(false)
        .with_inner_size(tao::dpi::LogicalSize::new(1100.0, 760.0))
        .build(&event_loop)
        .expect("Pencere oluşturulamadı");

    let (width, height) = window_size(&window);
    let toolbar = browser::create_toolbar(&window, proxy.clone(), browser::toolbar_bounds(width))?;
    let initial_address = browser::NEW_TAB_ADDRESS.to_owned();
    let initial_created_at = Instant::now();
    let initial_view = browser::create_page(
        &window,
        proxy.clone(),
        0,
        &initial_address,
        browser::page_bounds(width, height),
    )?;
    eprintln!(
        "[perf] tab=0 webview-created={:.1}ms",
        initial_created_at.elapsed().as_secs_f64() * 1000.0
    );
    let mut tabs = vec![Tab {
        id: 0,
        title: "Yeni Sekme".to_owned(),
        address: initial_address,
        sleep_when_inactive: true,
        sleep_pending: false,
        suspended: false,
        created_at: initial_created_at,
        ready_logged: false,
        memory_bytes: None,
        process_memory_bytes: None,
        process_memory_requested_at: None,
        view: initial_view,
    }];
    let mut active_tab = 0usize;
    let mut next_tab_id = 1usize;
    let mut pending_sleeps: Vec<(usize, Instant)> = Vec::new();
    update_toolbar(&toolbar, &tabs, active_tab);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let now = Instant::now();
        let mut due_tab_ids = Vec::new();
        pending_sleeps.retain(|(tab_id, deadline)| {
            if *deadline <= now {
                due_tab_ids.push(*tab_id);
                false
            } else {
                true
            }
        });
        let mut did_suspend_tab = false;
        for tab_id in due_tab_ids {
            if let Some(index) = tabs.iter().position(|tab| tab.id == tab_id)
                && index != active_tab
                && tabs[index].sleep_when_inactive
                && tabs[index].sleep_pending
            {
                browser::suspend_page(&tabs[index].view);
                tabs[index].sleep_pending = false;
                tabs[index].suspended = true;
                did_suspend_tab = true;
            }
        }
        if did_suspend_tab {
            update_toolbar(&toolbar, &tabs, active_tab);
        }

        match event {
            Event::UserEvent(UserEvent::Navigate(address)) => {
                tabs[active_tab].address = address.clone();
                let _ = tabs[active_tab].view.load_url(&address);
                update_toolbar(&toolbar, &tabs, active_tab);
            }
            Event::UserEvent(UserEvent::Back) => {
                browser::run_page_action(&tabs[active_tab].view, "back");
            }
            Event::UserEvent(UserEvent::Forward) => {
                browser::run_page_action(&tabs[active_tab].view, "forward");
            }
            Event::UserEvent(UserEvent::Reload) => {
                browser::run_page_action(&tabs[active_tab].view, "reload");
            }
            Event::UserEvent(UserEvent::NewTab(address)) => {
                let id = next_tab_id;
                next_tab_id += 1;
                let (width, height) = window_size(&window);
                let created_at = Instant::now();
                if let Ok(view) = browser::create_page(
                    &window,
                    proxy.clone(),
                    id,
                    &address,
                    browser::page_bounds(width, height),
                ) {
                    eprintln!(
                        "[perf] tab={} webview-created={:.1}ms",
                        id,
                        created_at.elapsed().as_secs_f64() * 1000.0
                    );
                    deactivate_tab(&mut tabs[active_tab], width, height, &mut pending_sleeps);
                    tabs.push(Tab {
                        id,
                        title: "Yeni sekme".to_owned(),
                        address: address.clone(),
                        sleep_when_inactive: true,
                        sleep_pending: false,
                        suspended: false,
                        created_at,
                        ready_logged: false,
                        memory_bytes: None,
                        process_memory_bytes: None,
                        process_memory_requested_at: None,
                        view,
                    });
                    active_tab = tabs.len() - 1;
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::UserEvent(UserEvent::PageReady { tab_id }) => {
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id)
                    && !tab.ready_logged
                {
                    eprintln!(
                        "[perf] tab={} dashboard-ready={:.1}ms",
                        tab_id,
                        tab.created_at.elapsed().as_secs_f64() * 1000.0
                    );
                    tab.ready_logged = true;
                }
            }
            Event::UserEvent(UserEvent::MemoryUpdate { tab_id, bytes }) => {
                let active_id = tabs[active_tab].id;
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    tab.memory_bytes = Some(bytes);
                    if active_id == tab_id {
                        let should_query_process = tab
                            .process_memory_requested_at
                            .is_none_or(|last| last.elapsed() >= Duration::from_secs(5));
                        if should_query_process {
                            tab.process_memory_requested_at = Some(Instant::now());
                            browser::request_page_memory_footprint(
                                &tab.view,
                                tab_id,
                                proxy.clone(),
                            );
                        }
                        let process_bytes = tab
                            .process_memory_bytes
                            .map_or_else(|| "null".to_owned(), |value| value.to_string());
                        let _ = toolbar.evaluate_script(&format!(
                            "window.setMemory({bytes}, {process_bytes});"
                        ));
                    }
                }
            }
            Event::UserEvent(UserEvent::ProcessMemoryUpdate { tab_id, bytes }) => {
                let active_id = tabs[active_tab].id;
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    tab.process_memory_bytes = Some(bytes);
                    if active_id == tab_id {
                        let page_bytes = tab
                            .memory_bytes
                            .map_or_else(|| "null".to_owned(), |value| value.to_string());
                        let _ = toolbar
                            .evaluate_script(&format!("window.setMemory({page_bytes}, {bytes});"));
                    }
                }
            }
            Event::UserEvent(UserEvent::MinimizeWindow) => window.set_minimized(true),
            Event::UserEvent(UserEvent::ToggleMaximizeWindow) => {
                window.set_maximized(!window.is_maximized());
            }
            Event::UserEvent(UserEvent::CloseWindow) => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::DragWindow) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UserEvent::CloseTab(index)) => {
                let index = if index == usize::MAX {
                    active_tab
                } else {
                    index
                };
                if tabs.len() > 1 && index < tabs.len() {
                    let was_active = index == active_tab;
                    let removed_tab_id = tabs[index].id;
                    pending_sleeps.retain(|(tab_id, _)| *tab_id != removed_tab_id);
                    tabs.remove(index);
                    if index < active_tab {
                        active_tab -= 1;
                    } else if was_active {
                        active_tab = active_tab.min(tabs.len() - 1);
                    }
                    if was_active {
                        activate_tab(&mut tabs[active_tab], &window, &mut pending_sleeps);
                    }
                    active_tab = active_tab.min(tabs.len() - 1);
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::UserEvent(UserEvent::ToggleKeepAwake(index)) if index < tabs.len() => {
                tabs[index].sleep_when_inactive = !tabs[index].sleep_when_inactive;
                if index != active_tab {
                    let (width, height) = window_size(&window);
                    if tabs[index].sleep_when_inactive {
                        schedule_tab_sleep(&mut tabs[index], &mut pending_sleeps);
                    } else {
                        pending_sleeps.retain(|(tab_id, _)| *tab_id != tabs[index].id);
                        tabs[index].sleep_pending = false;
                        if tabs[index].suspended {
                            browser::resume_page(&tabs[index].view);
                            tabs[index].suspended = false;
                        } else {
                            browser::resume_page(&tabs[index].view);
                        }
                        keep_awake_offscreen(&tabs[index], width, height);
                    }
                }
                update_toolbar(&toolbar, &tabs, active_tab);
            }
            Event::UserEvent(UserEvent::SwitchTab(index)) if index < tabs.len() => {
                if index != active_tab {
                    let (width, height) = window_size(&window);
                    deactivate_tab(&mut tabs[active_tab], width, height, &mut pending_sleeps);
                    active_tab = index;
                    activate_tab(&mut tabs[active_tab], &window, &mut pending_sleeps);
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::UserEvent(UserEvent::SwitchRelative(direction)) if !tabs.is_empty() => {
                let next = (active_tab as isize + direction as isize)
                    .rem_euclid(tabs.len() as isize) as usize;
                if next != active_tab {
                    let (width, height) = window_size(&window);
                    deactivate_tab(&mut tabs[active_tab], width, height, &mut pending_sleeps);
                    active_tab = next;
                    activate_tab(&mut tabs[active_tab], &window, &mut pending_sleeps);
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::UserEvent(UserEvent::SwitchLastTab) if !tabs.is_empty() => {
                let next = tabs.len() - 1;
                if next != active_tab {
                    let (width, height) = window_size(&window);
                    deactivate_tab(&mut tabs[active_tab], width, height, &mut pending_sleeps);
                    active_tab = next;
                    activate_tab(&mut tabs[active_tab], &window, &mut pending_sleeps);
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::UserEvent(UserEvent::FocusAddress) => {
                let _ = toolbar.evaluate_script("window.focusAddress();");
            }
            Event::UserEvent(UserEvent::AddressChanged { tab_id, address }) => {
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    if tab.address != address {
                        tab.memory_bytes = None;
                        tab.process_memory_bytes = None;
                        tab.process_memory_requested_at = None;
                    }
                    tab.address = address;
                    if tabs[active_tab].id == tab_id {
                        update_toolbar(&toolbar, &tabs, active_tab);
                    }
                }
            }
            Event::UserEvent(UserEvent::TitleChanged { tab_id, title }) => {
                let mut active_title_changed = false;
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    let title = title.trim();
                    if !title.is_empty() {
                        tab.title = title.chars().take(36).collect();
                        active_title_changed = tabs[active_tab].id == tab_id;
                    }
                }
                if active_title_changed {
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                let (width, height) = window_size(&window);
                let _ = toolbar.set_bounds(browser::toolbar_bounds(width));
                for (index, tab) in tabs.iter().enumerate() {
                    if index == active_tab {
                        let _ = tab.view.set_bounds(browser::page_bounds(width, height));
                    } else if tab.sleep_when_inactive {
                        let _ = tab.view.set_bounds(browser::page_bounds(width, height));
                    } else {
                        keep_awake_offscreen(tab, width, height);
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            _ => {}
        }

        if !matches!(*control_flow, ControlFlow::Exit) {
            *control_flow = pending_sleeps
                .iter()
                .map(|(_, deadline)| *deadline)
                .min()
                .map(ControlFlow::WaitUntil)
                .unwrap_or(ControlFlow::Wait);
        }
    });
}

fn window_size(window: &Window) -> (u32, u32) {
    let size = window.inner_size().to_logical::<u32>(window.scale_factor());
    (size.width, size.height)
}

fn update_toolbar(toolbar: &WebView, tabs: &[Tab], active_tab: usize) {
    let names = tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            let title = if tab.title.is_empty() {
                format!("Sekme {}", index + 1)
            } else {
                tab.title.clone()
            };
            format!(
                "{{title:'{}', keepAwake:{}, sleeping:{}, pending:{}}}",
                js_string(&title),
                !tab.sleep_when_inactive,
                tab.suspended,
                tab.sleep_pending
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let address = js_string(&tabs[active_tab].address);
    let memory = tabs[active_tab]
        .memory_bytes
        .map_or_else(|| "null".to_owned(), |bytes| bytes.to_string());
    let process_memory = tabs[active_tab]
        .process_memory_bytes
        .map_or_else(|| "null".to_owned(), |bytes| bytes.to_string());
    let script = format!(
        "window.renderTabs([{names}], {active_tab}); window.setAddress('{address}', true); window.setMemory({memory}, {process_memory});"
    );
    let _ = toolbar.evaluate_script(&script);
}

fn deactivate_tab(
    tab: &mut Tab,
    width: u32,
    height: u32,
    pending_sleeps: &mut Vec<(usize, Instant)>,
) {
    if tab.sleep_when_inactive {
        schedule_tab_sleep(tab, pending_sleeps);
    } else {
        browser::resume_page(&tab.view);
        keep_awake_offscreen(tab, width, height);
    }
}

fn schedule_tab_sleep(tab: &mut Tab, pending_sleeps: &mut Vec<(usize, Instant)>) {
    pending_sleeps.retain(|(tab_id, _)| *tab_id != tab.id);
    tab.sleep_pending = true;
    pending_sleeps.push((tab.id, Instant::now() + SLEEP_DELAY));
    let _ = tab.view.set_visible(false);
}

fn keep_awake_offscreen(tab: &Tab, width: u32, height: u32) {
    let _ = tab
        .view
        .set_bounds(browser::offscreen_page_bounds(width, height));
    let _ = tab.view.set_visible(true);
}

fn activate_tab(tab: &mut Tab, window: &Window, pending_sleeps: &mut Vec<(usize, Instant)>) {
    let (width, height) = window_size(window);
    pending_sleeps.retain(|(tab_id, _)| *tab_id != tab.id);
    tab.sleep_pending = false;
    if tab.suspended {
        browser::resume_page(&tab.view);
        tab.suspended = false;
    }
    let _ = tab.view.set_bounds(browser::page_bounds(width, height));
    let _ = tab.view.set_visible(true);
}

fn js_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}
