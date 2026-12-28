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
    history: Vec<String>,
    history_index: usize,
    awaiting_location: bool,
    icon: String,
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

impl Tab {
    fn record_address(&mut self, address: &str) {
        if self
            .history
            .get(self.history_index)
            .is_some_and(|current| current == address)
        {
            return;
        }
        if self.history_index > 0 && self.history[self.history_index - 1] == address {
            self.history_index -= 1;
        } else if self
            .history
            .get(self.history_index + 1)
            .is_some_and(|next| next == address)
        {
            self.history_index += 1;
        } else {
            self.history.truncate(self.history_index + 1);
            self.history.push(address.to_owned());
            self.history_index += 1;
        }
    }
}

const SETTINGS_PANEL_ID: usize = usize::MAX;

pub fn run() -> wry::Result<()> {
    let mut preferences = crate::state::preferences();
    let (mut saved_active, mut saved_addresses) = crate::state::session();
    let removed_settings = saved_addresses
        .iter()
        .take(saved_active)
        .filter(|address| address.as_str() == browser::SETTINGS_ADDRESS)
        .count();
    saved_active = saved_active.saturating_sub(removed_settings);
    saved_addresses.retain(|address| address != browser::SETTINGS_ADDRESS);
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Elite Browser")
        .with_background_color((17, 17, 17, 255))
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
    let _ = initial_view.set_visible(true);
    eprintln!(
        "[perf] tab=0 webview-created={:.1}ms",
        initial_created_at.elapsed().as_secs_f64() * 1000.0
    );
    let mut tabs = vec![Tab {
        id: 0,
        title: "Yeni Sekme".to_owned(),
        address: initial_address,
        history: vec![browser::NEW_TAB_ADDRESS.to_owned()],
        history_index: 0,
        awaiting_location: false,
        icon: String::new(),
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
    for address in saved_addresses {
        let id = next_tab_id;
        next_tab_id += 1;
        if let Ok(view) = browser::create_page(
            &window,
            proxy.clone(),
            id,
            &address,
            browser::page_bounds(width, height),
        ) {
            let _ = view.set_visible(false);
            let internal = address.starts_with("elite://");
            tabs.push(Tab {
                id,
                title: if address == browser::SETTINGS_ADDRESS {
                    "Ayarlar"
                } else {
                    "Yeni Sekme"
                }
                .to_owned(),
                address: address.clone(),
                history: if address == browser::NEW_TAB_ADDRESS {
                    vec![address.clone()]
                } else {
                    vec![browser::NEW_TAB_ADDRESS.to_owned(), address.clone()]
                },
                history_index: usize::from(address != browser::NEW_TAB_ADDRESS),
                awaiting_location: !internal,
                icon: String::new(),
                sleep_when_inactive: true,
                sleep_pending: false,
                suspended: false,
                created_at: Instant::now(),
                ready_logged: false,
                memory_bytes: None,
                process_memory_bytes: None,
                process_memory_requested_at: None,
                view,
            });
        }
    }
    if saved_active < tabs.len() && saved_active != 0 {
        let _ = tabs[0].view.set_visible(false);
        active_tab = saved_active;
        activate_tab(&mut tabs[active_tab], &window, &mut pending_sleeps);
    }
    let mut last_session: Option<(usize, Vec<String>)> = None;
    let mut settings_panel: Option<WebView> = None;
    let mut panel_layout = None;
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
            Event::UserEvent(UserEvent::SetTabMode(mode)) => {
                preferences.tab_mode = mode;
                let _ = crate::state::save_preferences(preferences);
                let _ = toolbar.evaluate_script(&format!("window.setTabMode?.('{}')", mode.code()));
            }
            Event::UserEvent(UserEvent::SetLanguage(language)) => {
                preferences.language = language;
                let _ = crate::state::save_preferences(preferences);
                let script = format!("window.setLanguage?.('{}')", language.code());
                let _ = toolbar.evaluate_script(&script);
                if let Some(panel) = settings_panel.as_ref() {
                    let _ = panel.evaluate_script(&script);
                }
                for tab in &tabs {
                    if tab.address.starts_with("elite://") {
                        let _ = tab.view.evaluate_script(&script);
                    }
                }
            }
            Event::UserEvent(UserEvent::ToolbarReady) => {
                update_toolbar(&toolbar, &tabs, active_tab);
            }
            Event::UserEvent(UserEvent::SetShowAdd(value)) => {
                preferences.show_add = value;
                let _ = crate::state::save_preferences(preferences);
                for tab in &tabs {
                    if tab.address == browser::NEW_TAB_ADDRESS {
                        let _ = tab
                            .view
                            .evaluate_script(&format!("window.setShowAdd({value})"));
                    }
                }
            }
            Event::UserEvent(UserEvent::ToggleSettingsPanel) => {
                if settings_panel.is_some() {
                    settings_panel = None;
                } else {
                    let (width, height) = window_size(&window);
                    settings_panel = browser::create_page(
                        &window,
                        proxy.clone(),
                        SETTINGS_PANEL_ID,
                        browser::SETTINGS_ADDRESS,
                        browser::settings_panel_bounds(width, height),
                    )
                    .ok();
                    if let Some(panel) = settings_panel.as_ref() {
                        let _ = panel.set_visible(true);
                    }
                }
            }
            Event::UserEvent(UserEvent::CloseSettingsPanel) => {
                settings_panel = None;
            }
            Event::UserEvent(UserEvent::ClearBrowsingData { tab_id }) => {
                if tab_id == SETTINGS_PANEL_ID {
                    if let Some(panel) = settings_panel.as_ref() {
                        browser::clear_browsing_data(panel, tab_id, proxy.clone());
                    }
                } else if let Some(tab) = tabs
                    .iter()
                    .find(|tab| tab.id == tab_id && tab.address == browser::SETTINGS_ADDRESS)
                {
                    browser::clear_browsing_data(&tab.view, tab_id, proxy.clone());
                }
            }
            Event::UserEvent(UserEvent::BrowsingDataCleared { tab_id, success }) => {
                if success {
                    for tab in &mut tabs {
                        tab.history = vec![tab.address.clone()];
                        tab.history_index = 0;
                        tab.awaiting_location = false;
                        tab.memory_bytes = None;
                        tab.process_memory_bytes = None;
                        tab.process_memory_requested_at = None;
                        if tab.address.starts_with("https://") || tab.address.starts_with("http://")
                        {
                            let _ = tab.view.load_url(&tab.address);
                        }
                    }
                }
                if tab_id == SETTINGS_PANEL_ID {
                    if let Some(panel) = settings_panel.as_ref() {
                        let _ =
                            panel.evaluate_script(&format!("window.dataClearResult?.({success})"));
                    }
                } else if let Some(tab) = tabs.iter().find(|tab| tab.id == tab_id) {
                    let _ = tab
                        .view
                        .evaluate_script(&format!("window.dataClearResult?.({success})"));
                }
                update_toolbar(&toolbar, &tabs, active_tab);
            }
            Event::UserEvent(UserEvent::Navigate(address)) => {
                if tabs[active_tab].id == 0 {
                    let _ = proxy.send_event(UserEvent::NewTab(address));
                    return;
                }
                tabs[active_tab].icon.clear();
                tabs[active_tab].record_address(&address);
                tabs[active_tab].awaiting_location = true;
                tabs[active_tab].address = address.clone();
                let _ = tabs[active_tab].view.load_url(&address);
                update_toolbar(&toolbar, &tabs, active_tab);
            }
            Event::UserEvent(UserEvent::Back) => {
                move_in_history(&mut tabs[active_tab], -1, &window, &proxy);
                panel_layout = None;
                update_toolbar(&toolbar, &tabs, active_tab);
            }
            Event::UserEvent(UserEvent::Forward) => {
                move_in_history(&mut tabs[active_tab], 1, &window, &proxy);
                panel_layout = None;
                update_toolbar(&toolbar, &tabs, active_tab);
            }
            Event::UserEvent(UserEvent::Reload) => {
                panel_layout = None;
                if tabs[active_tab].address == browser::NEW_TAB_ADDRESS {
                    let shortcuts = crate::shortcuts::base64(crate::shortcuts::load().as_bytes());
                    let _ = tabs[active_tab]
                        .view
                        .evaluate_script(&format!("window.refreshNewTab('{shortcuts}')"));
                } else if tabs[active_tab].address == browser::SETTINGS_ADDRESS {
                    let (width, height) = window_size(&window);
                    if let Ok(view) = browser::create_page(
                        &window,
                        proxy.clone(),
                        tabs[active_tab].id,
                        browser::SETTINGS_ADDRESS,
                        browser::page_bounds(width, height),
                    ) {
                        tabs[active_tab].view = view;
                        let _ = tabs[active_tab].view.set_visible(true);
                    }
                } else if tabs[active_tab].address == "about:blank" {
                    let (width, height) = window_size(&window);
                    if let Ok(view) = browser::create_page(
                        &window,
                        proxy.clone(),
                        tabs[active_tab].id,
                        browser::NEW_TAB_ADDRESS,
                        browser::page_bounds(width, height),
                    ) {
                        tabs[active_tab].view = view;
                        let _ = tabs[active_tab].view.set_visible(true);
                        tabs[active_tab].address = browser::NEW_TAB_ADDRESS.to_owned();
                        tabs[active_tab].icon.clear();
                        update_toolbar(&toolbar, &tabs, active_tab);
                    }
                } else {
                    browser::run_page_action(&tabs[active_tab].view, "reload");
                }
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
                    let _ = view.set_visible(true);
                    deactivate_tab(&mut tabs[active_tab], width, height, &mut pending_sleeps);
                    tabs.push(Tab {
                        id,
                        title: "Yeni sekme".to_owned(),
                        address: address.clone(),
                        history: if address == browser::NEW_TAB_ADDRESS {
                            vec![address.clone()]
                        } else {
                            vec![browser::NEW_TAB_ADDRESS.to_owned(), address.clone()]
                        },
                        history_index: usize::from(address != browser::NEW_TAB_ADDRESS),
                        awaiting_location: address != browser::NEW_TAB_ADDRESS,
                        icon: String::new(),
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
                if tabs.len() > 1 && index < tabs.len() && tabs[index].id != 0 {
                    let was_active = index == active_tab;
                    if was_active {
                        let next = if index + 1 < tabs.len() { index + 1 } else { index - 1 };
                        activate_tab(&mut tabs[next], &window, &mut pending_sleeps);
                    }
                    let removed_tab_id = tabs[index].id;
                    pending_sleeps.retain(|(tab_id, _)| *tab_id != removed_tab_id);
                    tabs.remove(index);
                    if index < active_tab {
                        active_tab -= 1;
                    } else if was_active {
                        active_tab = active_tab.min(tabs.len() - 1);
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
                    activate_tab(&mut tabs[index], &window, &mut pending_sleeps);
                    deactivate_tab(&mut tabs[active_tab], width, height, &mut pending_sleeps);
                    active_tab = index;
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::UserEvent(UserEvent::SwitchRelative(direction)) if !tabs.is_empty() => {
                let next = (active_tab as isize + direction as isize)
                    .rem_euclid(tabs.len() as isize) as usize;
                if next != active_tab {
                    let (width, height) = window_size(&window);
                    activate_tab(&mut tabs[next], &window, &mut pending_sleeps);
                    deactivate_tab(&mut tabs[active_tab], width, height, &mut pending_sleeps);
                    active_tab = next;
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::UserEvent(UserEvent::SwitchLastTab) if !tabs.is_empty() => {
                let next = tabs.len() - 1;
                if next != active_tab {
                    let (width, height) = window_size(&window);
                    activate_tab(&mut tabs[next], &window, &mut pending_sleeps);
                    deactivate_tab(&mut tabs[active_tab], width, height, &mut pending_sleeps);
                    active_tab = next;
                    update_toolbar(&toolbar, &tabs, active_tab);
                }
            }
            Event::UserEvent(UserEvent::FocusAddress) => {
                let _ = toolbar.evaluate_script("window.focusAddress();");
            }
            Event::UserEvent(UserEvent::NavigationStarted { tab_id, address }) => {
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    if tab.id == 0 || tab.address == address { return; }
                    if !tab.awaiting_location {
                        tab.record_address(&address);
                    }
                    if !tab.address.split('/').take(3).eq(address.split('/').take(3)) {
                        tab.icon.clear();
                    }
                    tab.address = address;
                    tab.awaiting_location = true;
                    if tabs[active_tab].id == tab_id {
                        update_toolbar(&toolbar, &tabs, active_tab);
                    }
                }
            }
            Event::UserEvent(UserEvent::AddressChanged { tab_id, address }) => {
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    if tab.address == browser::NEW_TAB_ADDRESS {
                        return;
                    }
                    if tab.awaiting_location {
                        tab.history[tab.history_index] = address.clone();
                        tab.awaiting_location = false;
                    } else {
                        tab.record_address(&address);
                    }
                    if tab.address != address {
                        if !tab
                            .address
                            .split('/')
                            .take(3)
                            .eq(address.split('/').take(3))
                        {
                            tab.icon.clear();
                        }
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
            Event::UserEvent(UserEvent::IconChanged { tab_id, icon }) => {
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    if tab.address == browser::NEW_TAB_ADDRESS {
                        return;
                    }
                    if tab.icon != icon {
                        tab.icon = icon;
                        update_toolbar(&toolbar, &tabs, active_tab);
                    }
                }
            }
            Event::UserEvent(UserEvent::TitleChanged { tab_id, title }) => {
                let mut active_title_changed = false;
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    if tab.address == browser::NEW_TAB_ADDRESS {
                        return;
                    }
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

        let (width, height) = window_size(&window);
        let layout = (tabs[active_tab].id, width, height, settings_panel.is_some());
        if panel_layout != Some(layout) {
            let content_width = if settings_panel.is_some() {
                width.saturating_sub(browser::settings_panel_width(width))
            } else {
                width
            };
            let _ = tabs[active_tab]
                .view
                .set_bounds(browser::page_bounds(content_width, height));
            if let Some(panel) = settings_panel.as_ref() {
                let _ = panel.set_bounds(browser::settings_panel_bounds(width, height));
            }
            panel_layout = Some(layout);
        }
        let session = (
            active_tab,
            tabs.iter()
                .skip(1)
                .map(|tab| tab.address.clone())
                .collect::<Vec<_>>(),
        );
        if last_session.as_ref() != Some(&session) {
            match crate::state::save_session(session.0, &session.1) {
                Ok(()) => last_session = Some(session),
                Err(error) => eprintln!("Could not save session: {error}"),
            }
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

fn move_in_history(
    tab: &mut Tab,
    direction: isize,
    window: &Window,
    proxy: &tao::event_loop::EventLoopProxy<UserEvent>,
) {
    let Some(index) = tab.history_index.checked_add_signed(direction) else {
        return;
    };
    let Some(address) = tab.history.get(index).cloned() else {
        return;
    };
    if address == browser::NEW_TAB_ADDRESS || address == browser::SETTINGS_ADDRESS {
        let (width, height) = window_size(window);
        let Ok(view) = browser::create_page(
            window,
            proxy.clone(),
            tab.id,
            &address,
            browser::page_bounds(width, height),
        ) else {
            return;
        };
        tab.view = view;
        let _ = tab.view.set_visible(true);
        tab.title = if address == browser::SETTINGS_ADDRESS {
            "Ayarlar"
        } else {
            "Yeni Sekme"
        }
        .to_owned();
    } else if !tab.address.starts_with("elite://") && tab.address != "about:blank" {
        browser::run_page_action(&tab.view, if direction < 0 { "back" } else { "forward" });
    } else if tab.view.load_url(&address).is_err() {
        return;
    }
    tab.history_index = index;
    tab.address = address;
    tab.awaiting_location = !tab.address.starts_with("elite://");
    tab.icon.clear();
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
                "{{id:{}, title:'{}', address:'{}', icon:'{}', home:{}, keepAwake:{}, sleeping:{}, pending:{}}}",
                tab.id,
                js_string(&title),
                js_string(&tab.address),
                js_string(&tab.icon),
                tab.id == 0,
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
        "window.renderTabs([{names}], {active_tab}); window.setAddress('{address}'); window.setMemory({memory}, {process_memory});"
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
    browser::suspend_page(&tab.view);
    tab.sleep_pending = false;
    tab.suspended = true;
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
