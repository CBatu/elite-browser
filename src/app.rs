use std::time::{Duration, Instant};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Fullscreen, Window, WindowBuilder},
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
    internal_interacted: bool,
    discard_eligible: bool,
    recreated_history: bool,
    sleep_pending: bool,
    suspended: bool,
    created_at: Instant,
    ready_logged: bool,
    memory_bytes: Option<u64>,
    heap_limit: Option<u64>,
    process_memory_bytes: Option<u64>,
    process_memory_requested_at: Option<Instant>,
    view: Option<WebView>,
}

impl Tab {
    fn view(&self) -> &WebView {
        self.view
            .as_ref()
            .expect("active or retained tab must have a view")
    }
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
    browser::set_toolbar_layout(
        preferences.toolbar_top,
        preferences.toolbar_gap,
        preferences.customize_toolbar,
    );
    let mut visits = crate::history::load();
    let mut history_off_since = crate::history::now();
    let mut private_loads = std::collections::HashMap::<usize, f64>::new();
    let mut private_tabs = std::collections::HashSet::<usize>::new();
    let (mut saved_active, mut saved_addresses) = crate::state::session();
    if !preferences.save_history {
        for (address, _) in &mut saved_addresses {
            if crate::history::valid_url(address) {
                *address = browser::NEW_TAB_ADDRESS.to_owned();
            }
        }
    }
    let removed_settings = saved_addresses
        .iter()
        .take(saved_active)
        .filter(|(address, _)| address.as_str() == browser::SETTINGS_ADDRESS)
        .count();
    saved_active = saved_active.saturating_sub(removed_settings);
    saved_addresses.retain(|(address, _)| address != browser::SETTINGS_ADDRESS);
    if saved_active > saved_addresses.len() {
        saved_active = 0;
    }
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Elite Browser")
        .with_background_color(if preferences.theme == crate::state::Theme::Light {
            (237, 240, 243, 255)
        } else {
            (17, 17, 17, 255)
        })
        .with_decorations(false)
        .with_inner_size(tao::dpi::LogicalSize::new(1100.0, 760.0))
        .build(&event_loop)
        .expect("Pencere oluşturulamadı");

    let (width, height) = window_size(&window);
    let toolbar = browser::create_toolbar(&window, proxy.clone(), browser::toolbar_bounds(width))?;
    let initial_address = browser::NEW_TAB_ADDRESS.to_owned();
    let initial_created_at = Instant::now();
    let initial_view = if saved_active == 0 {
        let view = browser::create_page(
            &window,
            proxy.clone(),
            0,
            &initial_address,
            browser::page_bounds(width, height),
        )?;
        let _ = view.set_visible(true);
        Some(view)
    } else {
        None
    };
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
        internal_interacted: false,
        discard_eligible: false,
        recreated_history: false,
        sleep_pending: false,
        suspended: false,
        created_at: initial_created_at,
        ready_logged: false,
        memory_bytes: None,
        heap_limit: None,
        process_memory_bytes: None,
        process_memory_requested_at: None,
        view: initial_view,
    }];
    let mut active_tab = 0usize;
    let mut next_tab_id = 1usize;
    let mut pending_sleeps: Vec<(usize, Instant)> = Vec::new();
    for (address, awake) in saved_addresses {
        let id = next_tab_id;
        next_tab_id += 1;
        // Restore metadata first. Only the selected tab is created synchronously.
        let view = None;
        {
            let internal = address.starts_with("elite://");
            tabs.push(Tab {
                id,
                title: if address == browser::SETTINGS_ADDRESS {
                    "Ayarlar"
                } else if address == browser::HISTORY_ADDRESS {
                    "Geçmiş"
                } else if !internal {
                    address
                        .split("://")
                        .nth(1)
                        .unwrap_or(&address)
                        .split('/')
                        .next()
                        .unwrap_or(&address)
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
                sleep_when_inactive: !awake,
                internal_interacted: false,
                discard_eligible: false,
                recreated_history: false,
                sleep_pending: false,
                suspended: false,
                created_at: Instant::now(),
                ready_logged: false,
                memory_bytes: None,
                heap_limit: None,
                process_memory_bytes: None,
                process_memory_requested_at: None,
                view,
            });
        }
    }
    if saved_active < tabs.len() && saved_active != 0 {
        if let Some(view) = tabs[0].view.as_ref() {
            let _ = view.set_visible(false);
        }
        if activate_tab(
            &mut tabs[saved_active],
            &window,
            &proxy,
            &mut pending_sleeps,
        ) {
            active_tab = saved_active;
        } else {
            tabs[0].view = Some(browser::create_page(
                &window,
                proxy.clone(),
                0,
                browser::NEW_TAB_ADDRESS,
                browser::page_bounds(width, height),
            )?);
            let _ = tabs[0].view().set_visible(true);
        }
    }
    if active_tab != 0 {
        tabs[0].view = None;
    }
    let mut pending_awake: std::collections::VecDeque<usize> = tabs
        .iter()
        .enumerate()
        .filter(|(index, tab)| {
            *index != active_tab && !tab.sleep_when_inactive && tab.view.is_none()
        })
        .map(|(_, tab)| tab.id)
        .collect();
    let mut next_awake =
        (!pending_awake.is_empty()).then(|| Instant::now() + Duration::from_secs(5));
    let mut warm_view: Option<(usize, WebView)> = None;
    let mut warm_ready = false;
    let mut next_warm = Some(Instant::now() + Duration::from_secs(4));
    for (index, tab) in tabs.iter_mut().enumerate() {
        if index == active_tab || tab.view.is_none() {
            continue;
        }
        if tab.sleep_when_inactive {
            schedule_tab_sleep(tab, &mut pending_sleeps);
        } else {
            keep_awake_background(tab);
        }
    }
    let mut last_session: Option<(usize, Vec<(String, bool)>)> = None;
    let mut settings_panel: Option<WebView> = None;
    let mut close_confirmation: Option<WebView> = None;
    let mut panel_layout = None;
    let mut focus_active = false;
    let mut page_fullscreen: Option<usize> = None;
    let mut previous_fullscreen: Option<Fullscreen> = None;
    let mut previous_maximized: Option<bool> = None;
    let mut focus_fullscreen_view = false;
    let mut fullscreen_controls: Option<WebView> = None;
    let mut controls_visible = false;
    let mut controls_until: Option<Instant> = None;
    let mut controls_suppressed: Option<Instant> = None;
    let mut next_player_poll: Option<Instant> = None;
    let resource_sender = crate::resources::start(proxy.clone());
    let mut next_resource_sample = Instant::now();
    let mut next_memory_report = Instant::now();
    let mut resource_details = false;
    let mut resource_panel: Option<WebView> = None;
    let mut last_resource_sample = crate::resources::Sample::default();
    let tab_panel = Some(browser::create_tab_panel(&window, proxy.clone(), width, height)?);
    let mut tab_panel_collapsed = false;
    let mut tab_panel_context_y = None;
    let mut tab_panel_visible = preferences.tab_mode != crate::state::TabMode::Top;
    if let Some(panel) = tab_panel.as_ref() {
        let _ = panel.set_visible(tab_panel_visible);
        let _ = panel.evaluate_script(&format!("window.setPanelMode?.('{}'); window.setCollapsed?.({tab_panel_collapsed})", preferences.tab_mode.code()));
    }
    update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
    #[cfg(feature = "benchmark")]
    crate::benchmark::start(proxy.clone());

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let session_may_have_changed = last_session.is_none() || matches!(&event,
            Event::UserEvent(UserEvent::NewTab(_) | UserEvent::NewBackgroundTab(_) | UserEvent::CloseTab(_) | UserEvent::CloseAllTabs |
                UserEvent::ToggleKeepAwake(_) | UserEvent::SwitchTab(_) |
                UserEvent::SwitchRelative(_) | UserEvent::SwitchLastTab |
                UserEvent::Navigate(_) | UserEvent::Back | UserEvent::Forward |
                UserEvent::NavigationStarted { .. } | UserEvent::AddressChanged { .. } |
                UserEvent::SetSaveHistory(_) | UserEvent::ClearHistory(_) | UserEvent::DeleteHistory { .. } |
                UserEvent::BrowsingDataCleared { .. }));
        let background_new_tab = matches!(&event, Event::UserEvent(UserEvent::NewBackgroundTab(_)));
        let now = Instant::now();
        if next_warm.is_some_and(|deadline| now >= deadline) && warm_view.is_none() {
            let id = next_tab_id;
            next_tab_id += 1;
            let (width, height) = window_size(&window);
            match browser::create_page(&window, proxy.clone(), id, browser::NEW_TAB_ADDRESS, browser::page_bounds(width, height)) {
                Ok(view) => {
                    browser::background_running_page(&view);
                    warm_ready = false;
                    warm_view = Some((id, view));
                    next_warm = None;
                }
                Err(_) => next_warm = Some(now + Duration::from_secs(15)),
            }
        }
        if next_awake.is_some_and(|deadline| now >= deadline) {
            if let Some(id) = pending_awake.pop_front() {
                if let Some(index) = tabs.iter().position(|tab| tab.id == id)
                    && index != active_tab
                    && !tabs[index].sleep_when_inactive
                    && tabs[index].view.is_none()
                    && ensure_tab_view(&mut tabs[index], &window, &proxy)
                {
                    keep_awake_background(&tabs[index]);
                }
            }
            next_awake = (!pending_awake.is_empty()).then(|| Instant::now() + Duration::from_secs(3));
        }
        if controls_until.is_some_and(|deadline| now >= deadline) {
            if let Some(panel) = fullscreen_controls.as_ref() { let _ = panel.set_visible(false); }
            controls_visible = false;
            controls_until = None;
            next_player_poll = None;
        }
        if controls_visible && next_player_poll.is_some_and(|deadline| now >= deadline) {
            if let Some(id) = page_fullscreen {
                if let Some(tab) = tabs.iter().find(|tab| tab.id == id) {
                    let state_proxy = proxy.clone();
                    let _ = tab.view().evaluate_script_with_callback(
                        "window.__elitePlayer?.state() ?? null",
                        move |json| { let _ = state_proxy.send_event(UserEvent::FullscreenState { tab_id: id, json }); }
                    );
                }
            }
            next_player_poll = Some(now + Duration::from_millis(750));
        }
        if now >= next_resource_sample {
            if let Some(ids) = browser::process_ids(&tabs[active_tab].view()) {
                if resource_sender.try_send((ids, resource_details)).is_err() {
                    next_resource_sample = now + Duration::from_secs(1);
                } else {
                    next_resource_sample = now + Duration::from_secs(if resource_details { 2 } else { 5 });
                }
            } else {
                next_resource_sample = now + Duration::from_secs(5);
            }
            if resource_details || now >= next_memory_report {
                let _ = tabs[active_tab].view().evaluate_script("window.__eliteReportMemory?.()");
                next_memory_report = now + Duration::from_secs(15);
            }
        }
        let mut due_tab_ids = Vec::new();
        pending_sleeps.retain(|(tab_id, deadline)| {
            if *deadline <= now {
                due_tab_ids.push(*tab_id);
                false
            } else {
                true
            }
        });
        let mut did_discard_tab = false;
        for tab_id in due_tab_ids {
            if let Some(index) = tabs.iter().position(|tab| tab.id == tab_id)
                && index != active_tab
                && tabs[index].sleep_when_inactive
                && tabs[index].suspended
                && tabs[index].discard_eligible
                && tabs[index].view.is_some()
            {
                tabs[index].view = None;
                #[cfg(feature = "benchmark")]
                crate::benchmark::record(&format!("discarded-tab-{tab_id}"), Instant::now());
                tabs[index].recreated_history = true;
                tabs[index].discard_eligible = false;
                tabs[index].sleep_pending = false;
                did_discard_tab = true;
            }
        }
        if did_discard_tab {
            update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
        }

        match event {
            #[cfg(feature = "benchmark")]
            Event::UserEvent(UserEvent::BenchmarkMark(name, sent)) => {
                if name == "restore-back-forward" {
                    let tab = &tabs[active_tab];
                    let ok = tab.recreated_history && tab.history_index > 0 && is_web_address(&tab.address);
                    crate::benchmark::record(if ok { "restore-history-ok" } else { "restore-history-failed" }, Instant::now());
                }
                crate::benchmark::record(&name, sent);
            }
            Event::UserEvent(UserEvent::InternalTabInteracted(id)) => {
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.internal_interacted = true;
                }
            }
            Event::UserEvent(UserEvent::PageDiscardEligibility(id, eligible)) => {
                #[cfg(feature = "benchmark")]
                if eligible {
                    crate::benchmark::record(&format!("loaded-tab-{id}"), Instant::now());
                }
                let active_id = tabs[active_tab].id;
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.discard_eligible = eligible;
                    if !eligible {
                        pending_sleeps.retain(|(tab_id, _)| *tab_id != id);
                    } else if tab.suspended && tab.sleep_when_inactive && tab.view.is_some() && tab.id != active_id {
                        pending_sleeps.retain(|(tab_id, _)| *tab_id != id);
                        pending_sleeps.push((id, Instant::now() + discard_delay()));
                    }
                }
            }
            Event::UserEvent(UserEvent::FullscreenActivity) => {
                if fullscreen_controls.is_some() && page_fullscreen.is_some()
                    && controls_suppressed.is_none_or(|deadline| Instant::now() >= deadline) {
                    if !controls_visible {
                        if let Some(panel) = fullscreen_controls.as_ref() {
                            let _ = panel.set_visible(true);
                            browser::raise_fullscreen_controls(panel);
                        }
                        controls_visible = true;
                        next_player_poll = Some(Instant::now());
                    }
                    controls_until = Some(Instant::now() + Duration::from_secs(3));
                }
            }
            Event::UserEvent(UserEvent::FullscreenControl(message)) => {
                if message == "activity" {
                    if controls_visible { controls_until = Some(Instant::now() + Duration::from_secs(3)); }
                } else if page_fullscreen == Some(tabs[active_tab].id) {
                    browser::fullscreen_action(tabs[active_tab].view(), &message);
                    if message == "action:exit" {
                        page_fullscreen = None;
                        fullscreen_controls = None;
                        controls_visible = false;
                        controls_until = None;
                        next_player_poll = None;
                        window.set_fullscreen(previous_fullscreen.take());
                        crate::window_frame::set_fullscreen_frame(&window, false);
                        if let Some(maximized) = previous_maximized.take() {
                            window.set_maximized(maximized);
                        }
                        panel_layout = None;
                    } else if message == "action:settings" {
                        if let Some(panel) = fullscreen_controls.as_ref() { let _ = panel.set_visible(false); }
                        controls_visible = false;
                        controls_until = None;
                        next_player_poll = None;
                        controls_suppressed = Some(Instant::now() + Duration::from_secs(8));
                    }
                }
            }
            Event::UserEvent(UserEvent::FullscreenState { tab_id, json }) => {
                if page_fullscreen == Some(tab_id) && controls_visible && json.starts_with('[') && json.len() < 512 {
                    if let Some(panel) = fullscreen_controls.as_ref() {
                        let _ = panel.evaluate_script(&format!("window.setState?.({json});"));
                    }
                }
            }
            Event::UserEvent(UserEvent::PageFullscreen { tab_id, enabled }) => {
                if enabled && tabs[active_tab].id == tab_id && page_fullscreen.is_none() {
                    previous_fullscreen = window.fullscreen();
                    previous_maximized = Some(window.is_maximized());
                    if window.is_maximized() {
                        window.set_maximized(false);
                    }
                    page_fullscreen = Some(tab_id);
                    focus_fullscreen_view = true;
                    settings_panel = None;
                    resource_panel = None;
                    resource_details = false;
                    let _ = toolbar.evaluate_script("window.setSettingsOpen?.(false)");
                    window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                    crate::window_frame::set_fullscreen_frame(&window, true);
                    let _ = toolbar.set_visible(false);
                    let _ = tabs[active_tab]
                        .view()
                        .set_bounds(browser::page_fullscreen_bounds(&window));
                    let _ = tabs[active_tab].view().set_visible(true);
                    let _ = tabs[active_tab].view().evaluate_script(include_str!("fullscreen_native.js"));
                    fullscreen_controls = None;
                    controls_visible = false;
                    controls_until = None;
                    next_player_poll = None;
                    controls_suppressed = None;
                    panel_layout = None;
                } else if !enabled && page_fullscreen == Some(tab_id) {
                    page_fullscreen = None;
                    fullscreen_controls = None;
                    controls_visible = false;
                    controls_until = None;
                    next_player_poll = None;
                    window.set_fullscreen(previous_fullscreen.take());
                    crate::window_frame::set_fullscreen_frame(&window, false);
                    if let Some(maximized) = previous_maximized.take() {
                        window.set_maximized(maximized);
                    }
                    panel_layout = None;
                }
            }
            Event::UserEvent(UserEvent::NavigationOptionsReady { tab_id }) => {
                if let Some(view) = tabs.iter().find(|tab| tab.id == tab_id).and_then(|tab| tab.view.as_ref()) {
                    let _ = view.evaluate_script(&navigation_options_script(preferences));
                }
            }
            Event::UserEvent(UserEvent::SetFocusTunnel(enabled)) => {
                preferences.focus_tunnel = enabled;
                if !enabled { focus_active = false; }
                let _ = crate::state::save_preferences(preferences);
                let _ = toolbar.evaluate_script(&format!("window.setFocusEnabled?.({enabled})"));
                update_navigation_options(&tabs, preferences);
            }
            Event::UserEvent(UserEvent::SetGestureNavigation(enabled)) => {
                preferences.gesture_navigation = enabled;
                let _ = crate::state::save_preferences(preferences);
                update_navigation_options(&tabs, preferences);
            }
            Event::UserEvent(UserEvent::ToggleFocusTunnel) => {
                if page_fullscreen.is_none() && preferences.focus_tunnel && is_web_address(&tabs[active_tab].address) {
                    focus_active = !focus_active;
                    if focus_active {
                        settings_panel = None;
                        resource_panel = None;
                        resource_details = false;
                        let _ = toolbar.evaluate_script("window.setSettingsOpen?.(false)");
                    }
                }
            }
            Event::UserEvent(UserEvent::ResourceDetails(enabled)) => {
                resource_details = enabled;
                next_resource_sample = Instant::now();
                if enabled && resource_panel.is_none() {
                    let (width, _) = window_size(&window);
                    let script = resource_panel_script(&last_resource_sample, &tabs[active_tab]);
                    resource_panel = browser::create_resource_panel(&window, width, &script).ok();
                } else if !enabled {
                    resource_panel = None;
                }
            }
            Event::UserEvent(UserEvent::ResourceUpdate(sample)) => {
                if sample != last_resource_sample {
                    let _ = toolbar.evaluate_script(&sample.script());
                    if let Some(panel) = resource_panel.as_ref() {
                        let _ = panel.evaluate_script(&resource_panel_script(&sample, &tabs[active_tab]));
                    }
                    last_resource_sample = sample;
                }
            }
            Event::UserEvent(UserEvent::ShortcutsChanged(value)) => {
                if let Err(error) = crate::shortcuts::save(&value) {
                    eprintln!("Could not save shortcuts: {error}");
                } else {
                    let encoded = crate::shortcuts::base64(value.as_bytes());
                    let script = format!("window.setShortcuts?.('{encoded}')");
                    for tab in &tabs {
                        if tab.address == browser::NEW_TAB_ADDRESS {
                            if let Some(view) = tab.view.as_ref() { let _ = view.evaluate_script(&script); }
                        }
                    }
                }
            }
            Event::UserEvent(UserEvent::AddTabShortcut(id)) => {
                if let Some(tab) = tabs.iter().find(|tab| tab.id == id) {
                    if tab.address.starts_with("https://") || tab.address.starts_with("http://") {
                        let entries = crate::shortcuts::base64(crate::shortcuts::load().as_bytes());
                        let url = crate::shortcuts::base64(tab.address.as_bytes());
                        let title = crate::shortcuts::base64(tab.title.as_bytes());
                        let _ = toolbar.evaluate_script(&format!(
                            "window.addTabShortcut?.('{entries}','{url}','{title}')"
                        ));
                    }
                }
            }
            Event::UserEvent(UserEvent::SetTabMode(mode)) => {
                preferences.tab_mode = mode;
                let _ = crate::state::save_preferences(preferences);
                let _ = toolbar.evaluate_script(&format!("window.setTabMode?.('{}')", mode.code()));
                let mode_script = format!("window.__eliteSetTabMode?.('{}')", mode.code());
                if let Some((_, view)) = warm_view.as_ref() { let _ = view.evaluate_script(&mode_script); }
                for tab in &tabs { if let Some(view) = tab.view.as_ref() { let _ = view.evaluate_script(&mode_script); } }
                if mode != crate::state::TabMode::Vertical { tab_panel_collapsed = false; }
                tab_panel_context_y = None;
                let _ = toolbar.evaluate_script(&format!("window.setTabPanelCollapsed?.({tab_panel_collapsed})"));
                browser::set_tab_panel_collapsed(tab_panel_collapsed);
                if let Some(panel) = tab_panel.as_ref() {
                    let (width, height) = window_size(&window);
                    let _ = panel.set_bounds(browser::tab_panel_bounds(mode, width, height, tab_panel_collapsed));
                    tab_panel_visible = mode != crate::state::TabMode::Top;
                    let _ = panel.set_visible(tab_panel_visible);
                    let _ = panel.evaluate_script(&format!("window.setPanelMode?.('{}'); window.setCollapsed?.({})", mode.code(), tab_panel_collapsed));
                }
                let (width, height) = window_size(&window);
                let _ = tabs[active_tab].view().set_bounds(browser::page_bounds(width, height));
                panel_layout = None;
                update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
            }
            Event::UserEvent(UserEvent::TabPanelMove(dx, dy)) => {
                if preferences.tab_mode == crate::state::TabMode::Floating {
                    let (width, height) = window_size(&window);
                    browser::move_tab_panel(dx, dy, width, height);
                    if let Some(panel) = tab_panel.as_ref() {
                        let _ = panel.set_bounds(browser::tab_panel_bounds(preferences.tab_mode, width, height, false));
                    }
                }
            }
            Event::UserEvent(UserEvent::TabPanelResize(edge, dx, dy)) => {
                if preferences.tab_mode == crate::state::TabMode::Floating {
                    let (width, height) = window_size(&window);
                    browser::resize_tab_panel(&edge, dx, dy, width, height);
                    if let Some(panel) = tab_panel.as_ref() {
                        let _ = panel.set_bounds(browser::tab_panel_bounds(preferences.tab_mode, width, height, false));
                    }
                }
            }
            Event::UserEvent(UserEvent::TabPanelCollapse) => {
                if preferences.tab_mode == crate::state::TabMode::Vertical {
                    tab_panel_context_y = None;
                    tab_panel_collapsed = !tab_panel_collapsed;
                    browser::set_tab_panel_collapsed(tab_panel_collapsed);
                    let _ = toolbar.evaluate_script(&format!("window.setTabPanelCollapsed?.({tab_panel_collapsed})"));
                    let (width, height) = window_size(&window);
                    if let Some(panel) = tab_panel.as_ref() {
                        let _ = panel.set_bounds(browser::tab_panel_bounds(preferences.tab_mode, width, height, tab_panel_collapsed));
                        let _ = panel.evaluate_script(&format!("window.setCollapsed?.({tab_panel_collapsed})"));
                    }
                    let _ = tabs[active_tab].view().set_bounds(browser::page_bounds(width, height));
                    raise_collapsed_tab_panel(preferences.tab_mode, tab_panel_collapsed, &tab_panel);
                    panel_layout = None;
                }
            }
            Event::UserEvent(UserEvent::TabPanelContext(y)) => {
                if preferences.tab_mode == crate::state::TabMode::Vertical && tab_panel_collapsed {
                    tab_panel_context_y = y;
                    let (width, height) = window_size(&window);
                    if let Some(panel) = tab_panel.as_ref() {
                        let bounds = y.map_or_else(
                            || browser::tab_panel_bounds(preferences.tab_mode, width, height, true),
                            |y| browser::tab_panel_context_bounds(width, height, y),
                        );
                        let _ = panel.set_bounds(bounds);
                        if y.is_some() { browser::raise_fullscreen_controls(panel); }
                    }
                }
            }
            Event::UserEvent(UserEvent::TabPanelToggle) => {
                if preferences.tab_mode == crate::state::TabMode::Floating {
                    tab_panel_visible = !tab_panel_visible;
                    if let Some(panel) = tab_panel.as_ref() {
                        let _ = panel.set_visible(tab_panel_visible);
                        if tab_panel_visible { let _ = panel.focus(); }
                        else { let _ = toolbar.focus(); }
                    }
                }
            }
            Event::UserEvent(UserEvent::SetCloseAllShortcut(enabled)) => {
                preferences.close_all_shortcut = enabled;
                let _ = crate::state::save_preferences(preferences);
                let script = format!("window.setCloseShortcut?.({enabled}); window.__eliteSetCloseAllShortcut?.({enabled})");
                let _ = toolbar.evaluate_script(&script);
                if let Some(panel) = settings_panel.as_ref() { let _ = panel.evaluate_script(&script); }
                if let Some(panel) = resource_panel.as_ref() { let _ = panel.evaluate_script(&script); }
                if let Some(panel) = tab_panel.as_ref() { let _ = panel.evaluate_script(&format!("window.setCloseAllEnabled?.({enabled})")); }
                if let Some((_, view)) = warm_view.as_ref() { let _ = view.evaluate_script(&script); }
                for tab in &tabs {
                    if let Some(view) = tab.view.as_ref() { let _ = view.evaluate_script(&script); }
                }
            }
            Event::UserEvent(UserEvent::SetToolbarCustomization(enabled)) => {
                preferences.customize_toolbar = enabled;
                browser::set_toolbar_layout(preferences.toolbar_top, preferences.toolbar_gap, enabled);
                let _ = crate::state::save_preferences(preferences);
                let (width, _) = window_size(&window);
                let _ = toolbar.set_bounds(browser::toolbar_bounds(width));
                let _ = toolbar.evaluate_script(&format!("window.setToolbarCustomization?.({enabled})"));
                panel_layout = None;
                if let Some(panel) = resource_panel.as_ref() { let _ = panel.set_bounds(browser::resource_panel_bounds(width)); }
            }
            Event::UserEvent(UserEvent::ToolbarLayout { top, gap, save }) => {
                if !preferences.customize_toolbar { return; }
                preferences.toolbar_top = top.min(160);
                preferences.toolbar_gap = gap.min(100);
                browser::set_toolbar_layout(preferences.toolbar_top, preferences.toolbar_gap, true);
                let (width, _) = window_size(&window);
                let _ = toolbar.set_bounds(browser::toolbar_bounds(width));
                if let Some(panel) = resource_panel.as_ref() { let _ = panel.set_bounds(browser::resource_panel_bounds(width)); }
                panel_layout = None;
                if save { let _ = crate::state::save_preferences(preferences); }
            }
            Event::UserEvent(UserEvent::SetSearchWidth(width)) => {
                preferences.search_width = width;
                let _ = crate::state::save_preferences(preferences);
            }
            Event::UserEvent(UserEvent::SetLanguage(language)) => {
                preferences.language = language;
                let _ = crate::state::save_preferences(preferences);
                let script = format!("window.setLanguage?.('{}')", language.code());
                let _ = toolbar.evaluate_script(&script);
                if let Some(panel) = settings_panel.as_ref() {
                    let _ = panel.evaluate_script(&script);
                }
                if let Some(panel) = resource_panel.as_ref() {
                    let _ = panel.evaluate_script(&script);
                }
                if let Some(panel) = tab_panel.as_ref() { let _ = panel.evaluate_script(&script); }
                for tab in &tabs {
                    if let Some(view) = tab.view.as_ref() {
                        if tab.address.starts_with("elite://") { let _ = view.evaluate_script(&script); }
                        else { let _ = view.evaluate_script(&format!("window.__eliteSetLinkLanguage?.('{}')", language.code())); }
                    }
                }
            }
            Event::UserEvent(UserEvent::SetTheme(theme)) => {
                preferences.theme = theme;
                let _ = crate::state::save_preferences(preferences);
                let script = format!("window.setTheme?.('{}')", theme.code());
                let _ = toolbar.evaluate_script(&script);
                if let Some((_, view)) = warm_view.as_ref() { let _ = view.evaluate_script(&script); }
                if let Some(panel) = settings_panel.as_ref() { let _ = panel.evaluate_script(&script); }
                if let Some(panel) = resource_panel.as_ref() { let _ = panel.evaluate_script(&script); }
                if let Some(panel) = tab_panel.as_ref() { let _ = panel.evaluate_script(&script); }
                for tab in &tabs {
                    if tab.address.starts_with("elite://") {
                        if let Some(view) = tab.view.as_ref() { let _ = view.evaluate_script(&script); }
                    }
                }
            }
            Event::UserEvent(UserEvent::SetSaveHistory(enabled)) => {
                preferences.save_history = enabled;
                if !enabled {
                    history_off_since = crate::history::now();
                    private_tabs.extend(tabs.iter().filter(|tab| crate::history::valid_url(&tab.address)).map(|tab| tab.id));
                }
                let _ = crate::state::save_preferences(preferences);
                for tab in tabs.iter().filter(|tab| tab.address == browser::HISTORY_ADDRESS) {
                    if let Some(view) = tab.view.as_ref() {
                        let _ = view.evaluate_script(&format!("window.setHistoryEnabled?.({enabled})"));
                    }
                }
            }
            Event::UserEvent(UserEvent::PageLoadFinished(id)) => {
                let since = private_loads.remove(&id).or_else(||
                    (!preferences.save_history).then_some(history_off_since));
                if let Some(since) = since {
                    if let Some(view) = tabs.iter().find(|tab| tab.id == id).and_then(|tab| tab.view.as_ref()) {
                        browser::clear_history_since(view, since);
                    }
                }
            }
            Event::UserEvent(UserEvent::OpenHistory(index)) => {
                if let Some(entry) = visits.get(index) {
                    settings_panel = None;
                    let _ = toolbar.evaluate_script("window.setSettingsOpen?.(false)");
                    let _ = proxy.send_event(UserEvent::Navigate(entry.url.clone()));
                }
            }
            Event::UserEvent(UserEvent::OpenHistoryPage) => {
                settings_panel = None;
                let _ = toolbar.evaluate_script("window.setSettingsOpen?.(false)");
                let _ = proxy.send_event(UserEvent::NewTab(browser::HISTORY_ADDRESS.to_owned()));
            }
            Event::UserEvent(UserEvent::ClearHistory(tab_id)) => {
                if visits.is_empty() {
                    if let Some(view) = tabs.iter().find(|tab| tab.id == tab_id && tab.address == browser::HISTORY_ADDRESS).and_then(|tab| tab.view.as_ref()) {
                        let _ = view.evaluate_script("window.historyEmpty?.()");
                    }
                    return;
                }
                let saved = crate::history::save(&[]).is_ok();
                if saved {
                    visits.clear();
                    private_tabs.extend(tabs.iter().filter(|tab| crate::history::valid_url(&tab.address)).map(|tab| tab.id));
                }
                refresh_history_views(&tabs, &visits);
                if let Some(view) = tabs.iter().find(|tab| tab.id == tab_id && tab.address == browser::HISTORY_ADDRESS).and_then(|tab| tab.view.as_ref()) {
                    if saved {
                        browser::clear_browser_history(view, tab_id, proxy.clone());
                    } else {
                        let _ = view.evaluate_script("window.dataClearResult?.(false)");
                    }
                }
            }
            Event::UserEvent(UserEvent::DeleteHistory { tab_id, url, visited }) => {
                let Some(remaining) = crate::history::without_visit(&visits, &url, visited) else { return; };
                let saved = crate::history::save(&remaining).is_ok();
                if saved {
                    visits = remaining;
                    private_tabs.extend(tabs.iter().filter(|tab| tab.address == url).map(|tab| tab.id));
                    refresh_history_views(&tabs, &visits);
                }
                if let Some(view) = tabs.iter().find(|tab| tab.id == tab_id && tab.address == browser::HISTORY_ADDRESS).and_then(|tab| tab.view.as_ref()) {
                    if saved {
                        browser::clear_browser_history(view, tab_id, proxy.clone());
                    } else {
                        let _ = view.evaluate_script("window.dataClearResult?.(false)");
                    }
                }
            }
            Event::UserEvent(UserEvent::ToolbarReady) => {
                update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
            }
            Event::UserEvent(UserEvent::SetShowAdd(value)) => {
                preferences.show_add = value;
                let _ = crate::state::save_preferences(preferences);
                for tab in &tabs {
                    if tab.address == browser::NEW_TAB_ADDRESS {
                        if let Some(view) = tab.view.as_ref() {
                            let _ = view.evaluate_script(&format!("window.setShowAdd({value})"));
                        }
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
                let _ = toolbar.evaluate_script(&format!("window.setSettingsOpen?.({})", settings_panel.is_some()));
            }
            Event::UserEvent(UserEvent::CloseSettingsPanel) => {
                settings_panel = None;
                let _ = toolbar.evaluate_script("window.setSettingsOpen?.(false)");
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
                    browser::clear_browsing_data(&tab.view(), tab_id, proxy.clone());
                }
            }
            Event::UserEvent(UserEvent::BrowsingDataCleared { tab_id, success, all }) => {
                if all && success {
                    visits.clear();
                    let _ = crate::history::save(&visits);
                    private_tabs.extend(tabs.iter().filter(|tab| crate::history::valid_url(&tab.address)).map(|tab| tab.id));
                    for tab in &mut tabs {
                        tab.history = vec![tab.address.clone()];
                        tab.history_index = 0;
                    }
                    refresh_history_views(&tabs, &visits);
                }
                if tab_id == SETTINGS_PANEL_ID {
                    if let Some(panel) = settings_panel.as_ref() {
                        let _ =
                            panel.evaluate_script(&format!("window.dataClearResult?.({success})"));
                    }
                } else if let Some(view) = tabs.iter().find(|tab| tab.id == tab_id).and_then(|tab| tab.view.as_ref()) {
                    let _ = view.evaluate_script(&format!("window.dataClearResult?.({success})"));
                }
                update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
            }
            Event::UserEvent(UserEvent::Navigate(address)) => {
                if tabs[active_tab].id == 0 {
                    let _ = proxy.send_event(UserEvent::NewTab(address));
                    return;
                }
                tabs[active_tab].icon.clear();
                tabs[active_tab].discard_eligible = false;
                tabs[active_tab].record_address(&address);
                tabs[active_tab].awaiting_location = true;
                tabs[active_tab].address = address.clone();
                let _ = tabs[active_tab].view().load_url(&address);
                update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                sync_toolbar_address(&toolbar, &tabs[active_tab].address);
            }
            Event::UserEvent(UserEvent::Back) => {
                move_in_history(&mut tabs[active_tab], -1, &window, &proxy);
                panel_layout = None;
                update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                sync_toolbar_address(&toolbar, &tabs[active_tab].address);
            }
            Event::UserEvent(UserEvent::Forward) => {
                move_in_history(&mut tabs[active_tab], 1, &window, &proxy);
                panel_layout = None;
                update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                sync_toolbar_address(&toolbar, &tabs[active_tab].address);
            }
            Event::UserEvent(UserEvent::Reload) => {
                panel_layout = None;
                if tabs[active_tab].address == browser::NEW_TAB_ADDRESS {
                    let shortcuts = crate::shortcuts::base64(crate::shortcuts::load().as_bytes());
                    let _ = tabs[active_tab]
                        .view()
                        .evaluate_script(&format!("window.refreshNewTab('{shortcuts}')"));
                } else if tabs[active_tab].address == browser::SETTINGS_ADDRESS || tabs[active_tab].address == browser::HISTORY_ADDRESS {
                    let (width, height) = window_size(&window);
                    if let Ok(view) = browser::create_page(
                        &window,
                        proxy.clone(),
                        tabs[active_tab].id,
                        &tabs[active_tab].address,
                        browser::page_bounds(width, height),
                    ) {
                        tabs[active_tab].view = Some(view);
                        let _ = tabs[active_tab].view().set_visible(true);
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
                        tabs[active_tab].view = Some(view);
                        let _ = tabs[active_tab].view().set_visible(true);
                        tabs[active_tab].address = browser::NEW_TAB_ADDRESS.to_owned();
                        tabs[active_tab].icon.clear();
                        update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                    }
                } else {
                    browser::run_page_action(&tabs[active_tab].view(), "reload");
                }
            }
            Event::UserEvent(UserEvent::NewTab(address) | UserEvent::NewBackgroundTab(address)) => {
                let (width, height) = window_size(&window);
                let created_at = Instant::now();
                let use_warm = address == browser::NEW_TAB_ADDRESS || crate::history::valid_url(&address);
                let prepared = if use_warm && warm_ready { warm_view.take() } else { None };
                let (id, view) = if let Some((id, view)) = prepared {
                    #[cfg(feature = "benchmark")]
                    crate::benchmark::record("warm-tab-used", Instant::now());
                    warm_ready = false;
                    next_warm = Some(Instant::now() + Duration::from_secs(3));
                    browser::resume_page(&view);
                    let _ = view.evaluate_script(&format!("window.setTheme?.('{}')", preferences.theme.code()));
                    let _ = view.set_visible(!background_new_tab);
                    let _ = view.set_bounds(browser::page_bounds(width, height));
                    let result = if address != browser::NEW_TAB_ADDRESS && view.load_url(&address).is_err() {
                        drop(view);
                        browser::create_page(&window, proxy.clone(), id, &address, browser::page_bounds(width, height))
                    } else { Ok(view) };
                    (id, result)
                } else {
                    let id = next_tab_id;
                    next_tab_id += 1;
                    (id, browser::create_page(&window, proxy.clone(), id, &address, browser::page_bounds(width, height)))
                };
                if let Ok(view) = view {
                    eprintln!(
                        "[perf] tab={} webview-created={:.1}ms",
                        id,
                        created_at.elapsed().as_secs_f64() * 1000.0
                    );
                    let _ = view.set_visible(!background_new_tab);
                    if !background_new_tab {
                        deactivate_tab(&mut tabs[active_tab], &mut pending_sleeps);
                    } else {
                        browser::background_running_page(&view);
                    }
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
                        internal_interacted: false,
                        discard_eligible: false,
                        recreated_history: false,
                        sleep_pending: false,
                        suspended: false,
                        created_at,
                        ready_logged: false,
                        memory_bytes: None,
                        heap_limit: None,
                        process_memory_bytes: None,
                        process_memory_requested_at: None,
                        view: Some(view),
                    });
                    if !background_new_tab {
                        active_tab = tabs.len() - 1;
                        if address == browser::NEW_TAB_ADDRESS { sync_shortcuts(&tabs[active_tab]); }
                    }
                    #[cfg(feature = "benchmark")]
                    if background_new_tab {
                        crate::benchmark::record("background-tab-kept-active", Instant::now());
                    }
                    update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                    raise_collapsed_tab_panel(preferences.tab_mode, tab_panel_collapsed, &tab_panel);
                }
            }
            Event::UserEvent(UserEvent::PageReady { tab_id }) => {
                #[cfg(feature = "benchmark")]
                if tabs.iter().any(|tab| tab.id == tab_id && tab.address == browser::HISTORY_ADDRESS) {
                    crate::benchmark::record("history-page-ready", Instant::now());
                }
                if let Some((id, view)) = warm_view.as_ref() && *id == tab_id {
                    #[cfg(feature = "benchmark")]
                    crate::benchmark::record("warm-tab-ready", Instant::now());
                    browser::suspend_page(view);
                    warm_ready = true;
                    return;
                }
                if let Some(tab) = tabs.iter().find(|tab| tab.id == tab_id && tab.address == browser::NEW_TAB_ADDRESS && tab.view.is_some()) {
                    sync_shortcuts(tab);
                }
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
            Event::UserEvent(UserEvent::MemoryUpdate { tab_id, bytes, limit }) => {
                let active_id = tabs[active_tab].id;
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    let changed = tab.memory_bytes != Some(bytes) || tab.heap_limit != limit;
                    tab.memory_bytes = Some(bytes);
                    tab.heap_limit = limit;
                    if active_id == tab_id {
                        let should_query_process = resource_details && tab
                            .process_memory_requested_at
                            .is_none_or(|last| last.elapsed() >= Duration::from_secs(5));
                        if should_query_process {
                            tab.process_memory_requested_at = Some(Instant::now());
                            browser::request_page_memory_footprint(
                                &tab.view(),
                                tab_id,
                                proxy.clone(),
                            );
                        }
                        if !changed { return; }
                        let process_bytes = tab
                            .process_memory_bytes
                            .map_or_else(|| "null".to_owned(), |value| value.to_string());
                        let limit = limit.map_or_else(|| "null".to_owned(), |v| v.to_string());
                        let _ = toolbar.evaluate_script(&format!(
                            "window.setMemory({bytes}, {process_bytes}, {limit});"
                        ));
                    }
                }
            }
            Event::UserEvent(UserEvent::ProcessMemoryUpdate { tab_id, bytes }) => {
                let active_id = tabs[active_tab].id;
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    if tab.process_memory_bytes == Some(bytes) { return; }
                    tab.process_memory_bytes = Some(bytes);
                    if active_id == tab_id {
                        let page_bytes = tab
                            .memory_bytes
                            .map_or_else(|| "null".to_owned(), |value| value.to_string());
                        let limit = tab.heap_limit.map_or_else(|| "null".to_owned(), |v| v.to_string());
                        let _ = toolbar
                            .evaluate_script(&format!("window.setMemory({page_bytes}, {bytes}, {limit});"));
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
            Event::UserEvent(UserEvent::CloseAllTabs) => {
                if tabs.len() <= 1 || close_confirmation.is_some() {
                    return;
                }
                let (width, height) = window_size(&window);
                close_confirmation = browser::create_close_confirmation(&window, proxy.clone(), width, height).ok();
                if let Some(panel) = close_confirmation.as_ref() {
                    let _ = panel.set_visible(true);
                    let _ = panel.focus();
                }
            }
            Event::UserEvent(UserEvent::ConfirmCloseAllTabs(confirmed)) => {
                if close_confirmation.take().is_none() { return; }
                if !confirmed || !preferences.close_all_shortcut {
                    if let Some(view) = tabs[active_tab].view.as_ref() { let _ = view.focus(); }
                    return;
                }
                if tabs.len() > 1 && activate_tab(&mut tabs[0], &window, &proxy, &mut pending_sleeps) {
                    tabs.truncate(1);
                    active_tab = 0;
                    pending_sleeps.retain(|(id, _)| *id == 0);
                    private_tabs.retain(|id| *id == 0);
                    private_loads.retain(|id, _| *id == 0);
                    settings_panel = None;
                    let _ = toolbar.evaluate_script("window.setSettingsOpen?.(false)");
                    update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                    #[cfg(feature = "benchmark")]
                    crate::benchmark::record("all-tabs-closed", Instant::now());
                }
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
                        if !activate_tab(&mut tabs[next], &window, &proxy, &mut pending_sleeps) { return; }
                    }
                    let removed_tab_id = tabs[index].id;
                    private_tabs.remove(&removed_tab_id);
                    private_loads.remove(&removed_tab_id);
                    pending_sleeps.retain(|(tab_id, _)| *tab_id != removed_tab_id);
                    tabs.remove(index);
                    if index < active_tab {
                        active_tab -= 1;
                    } else if was_active {
                        active_tab = active_tab.min(tabs.len() - 1);
                    }
                    active_tab = active_tab.min(tabs.len() - 1);
                    update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                }
            }
            Event::UserEvent(UserEvent::ToggleKeepAwake(index)) if index < tabs.len() && tabs[index].id != 0 => {
                tabs[index].sleep_when_inactive = !tabs[index].sleep_when_inactive;
                if index != active_tab {
                    if tabs[index].sleep_when_inactive {
                        schedule_tab_sleep(&mut tabs[index], &mut pending_sleeps);
                    } else {
                        if !ensure_tab_view(&mut tabs[index], &window, &proxy) {
                            tabs[index].sleep_when_inactive = true;
                            update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                            return;
                        }
                        pending_sleeps.retain(|(tab_id, _)| *tab_id != tabs[index].id);
                        tabs[index].sleep_pending = false;
                        if tabs[index].suspended {
                            browser::resume_page(&tabs[index].view());
                            tabs[index].suspended = false;
                        } else {
                            browser::resume_page(&tabs[index].view());
                        }
                        keep_awake_background(&tabs[index]);
                    }
                }
                update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
            }
            Event::UserEvent(UserEvent::SwitchTab(index)) if index < tabs.len() => {
                if index != active_tab {
                    if !activate_tab(&mut tabs[index], &window, &proxy, &mut pending_sleeps) { return; }
                    deactivate_tab(&mut tabs[active_tab], &mut pending_sleeps);
                    active_tab = index;
                    update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                    raise_collapsed_tab_panel(preferences.tab_mode, tab_panel_collapsed, &tab_panel);
                }
            }
            Event::UserEvent(UserEvent::SwitchRelative(direction)) if !tabs.is_empty() => {
                let next = (active_tab as isize + direction as isize)
                    .rem_euclid(tabs.len() as isize) as usize;
                if next != active_tab {
                    if !activate_tab(&mut tabs[next], &window, &proxy, &mut pending_sleeps) { return; }
                    deactivate_tab(&mut tabs[active_tab], &mut pending_sleeps);
                    active_tab = next;
                    update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                    raise_collapsed_tab_panel(preferences.tab_mode, tab_panel_collapsed, &tab_panel);
                }
            }
            Event::UserEvent(UserEvent::SwitchLastTab) if !tabs.is_empty() => {
                let next = tabs.len() - 1;
                if next != active_tab {
                    if !activate_tab(&mut tabs[next], &window, &proxy, &mut pending_sleeps) { return; }
                    deactivate_tab(&mut tabs[active_tab], &mut pending_sleeps);
                    active_tab = next;
                    update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                    raise_collapsed_tab_panel(preferences.tab_mode, tab_panel_collapsed, &tab_panel);
                }
            }
            Event::UserEvent(UserEvent::FocusAddress) => {
                if focus_active {
                    focus_active = false;
                    let _ = toolbar.set_visible(true);
                }
                let _ = toolbar.evaluate_script("window.focusAddress();");
            }
            Event::UserEvent(UserEvent::NavigationStarted { tab_id, address }) => {
                if crate::history::valid_url(&address) {
                    if preferences.save_history { private_tabs.remove(&tab_id); }
                    else { private_tabs.insert(tab_id); }
                }
                if !preferences.save_history && crate::history::valid_url(&address)
                    && tabs.iter().any(|tab| tab.id == tab_id) {
                    private_loads.insert(tab_id, history_off_since);
                }
                if preferences.save_history && tabs.iter().any(|tab| tab.id == tab_id)
                    && crate::history::visit(&mut visits, &address)
                {
                    let _ = crate::history::save(&visits);
                    refresh_history_views(&tabs, &visits);
                }
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    if tab.id == 0 || tab.address == address { return; }
                    tab.discard_eligible = false;
                    if !tab.awaiting_location {
                        tab.record_address(&address);
                    }
                    if !tab.address.split('/').take(3).eq(address.split('/').take(3)) {
                        tab.icon.clear();
                    }
                    tab.address = address;
                    tab.awaiting_location = true;
                    if tabs[active_tab].id == tab_id {
                        update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                        sync_toolbar_address(&toolbar, &tabs[active_tab].address);
                    }
                }
            }
            Event::UserEvent(UserEvent::AddressChanged { tab_id, address }) => {
                if crate::history::valid_url(&address) {
                    if !preferences.save_history { private_tabs.insert(tab_id); }
                }
                if !preferences.save_history && crate::history::valid_url(&address)
                    && !private_loads.contains_key(&tab_id) {
                    if let Some(view) = tabs.iter().find(|tab| tab.id == tab_id).and_then(|tab| tab.view.as_ref()) {
                        browser::clear_history_since(view, history_off_since);
                    }
                }
                if preferences.save_history && !private_tabs.contains(&tab_id) && tabs.iter().any(|tab| tab.id == tab_id)
                    && crate::history::visit(&mut visits, &address)
                {
                    let _ = crate::history::save(&visits);
                    refresh_history_views(&tabs, &visits);
                }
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
                        tab.heap_limit = None;
                        tab.process_memory_bytes = None;
                        tab.process_memory_requested_at = None;
                    }
                    tab.address = address;
                    if tabs[active_tab].id == tab_id {
                        update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                        sync_toolbar_address(&toolbar, &tabs[active_tab].address);
                    }
                }
            }
            Event::UserEvent(UserEvent::IconChanged { tab_id, icon }) => {
                if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                    if tab.address == browser::NEW_TAB_ADDRESS {
                        return;
                    }
                    if tab.icon != icon {
                        tab.icon = icon.clone();
                        if preferences.save_history && icon.len() <= 65_536 {
                            if let Some(entry) = visits.iter_mut().find(|entry| entry.url == tab.address) {
                                if entry.icon != icon {
                                    entry.icon = icon;
                                    let _ = crate::history::save(&visits);
                                    refresh_history_views(&tabs, &visits);
                                }
                            }
                        }
                        update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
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
                        if preferences.save_history {
                            if let Some(entry) = visits.iter_mut().find(|entry| entry.url == tab.address) {
                                let full_title: String = title.chars().take(200).collect();
                                if entry.title != full_title {
                                    entry.title = full_title;
                                    let _ = crate::history::save(&visits);
                                    refresh_history_views(&tabs, &visits);
                                }
                            }
                        }
                        active_title_changed = tabs[active_tab].id == tab_id;
                    }
                }
                if active_title_changed {
                    update_toolbar(&toolbar, &tabs, active_tab, &tab_panel);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                panel_layout = None;
                let (width, height) = window_size(&window);
                if let Some(panel) = close_confirmation.as_ref() {
                    let _ = panel.set_bounds(browser::confirmation_bounds(width, height));
                }
                let _ = toolbar.set_bounds(browser::toolbar_bounds(width));
                if let Some(panel) = fullscreen_controls.as_ref() {
                    let _ = panel.set_bounds(browser::fullscreen_controls_bounds(&window));
                }
                if let Some(panel) = resource_panel.as_ref() {
                    let _ = panel.set_bounds(browser::resource_panel_bounds(width));
                }
                if let Some(panel) = tab_panel.as_ref() {
                    let bounds = tab_panel_context_y.map_or_else(
                        || browser::tab_panel_bounds(preferences.tab_mode, width, height, tab_panel_collapsed),
                        |y| browser::tab_panel_context_bounds(width, height, y),
                    );
                    let _ = panel.set_bounds(bounds);
                    raise_collapsed_tab_panel(preferences.tab_mode, tab_panel_collapsed, &tab_panel);
                }
                for (index, tab) in tabs.iter().enumerate() {
                    if tab.view.is_none() { continue; }
                    if index == active_tab {
                        let bounds = if page_fullscreen.is_some() {
                            browser::page_fullscreen_bounds(&window)
                        } else if focus_active {
                            let size = window.inner_size();
                            browser::focus_bounds(size.width, size.height)
                        } else {
                            browser::page_bounds(width, height)
                        };
                        let _ = tab.view().set_bounds(bounds);
                        if page_fullscreen.is_some() {
                            let _ = tab.view().focus();
                        }
                    } else if tab.sleep_when_inactive {
                        let _ = tab.view().set_bounds(browser::page_bounds(width, height));
                    } else {
                        keep_awake_background(tab);
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            Event::WindowEvent { event: WindowEvent::Focused(false), .. } => {
                resource_panel = None;
                resource_details = false;
                next_resource_sample = Instant::now();
            }
            _ => {}
        }

        let (width, height) = window_size(&window);
        if page_fullscreen.is_some_and(|id| id != tabs[active_tab].id)
            || (page_fullscreen.is_some() && !is_web_address(&tabs[active_tab].address))
        {
            if let Some(id) = page_fullscreen {
                if let Some(view) = tabs.iter().find(|tab| tab.id == id).and_then(|tab| tab.view.as_ref()) {
                    let _ = view.evaluate_script("if (document.fullscreenElement) document.exitFullscreen().catch(() => {});");
                }
            }
            page_fullscreen = None;
            fullscreen_controls = None;
            controls_visible = false;
            controls_until = None;
            next_player_poll = None;
            window.set_fullscreen(previous_fullscreen.take());
            crate::window_frame::set_fullscreen_frame(&window, false);
            if let Some(maximized) = previous_maximized.take() {
                window.set_maximized(maximized);
            }
            panel_layout = None;
        }
        if focus_active && !is_web_address(&tabs[active_tab].address) {
            focus_active = false;
        }
        let immersive = focus_active || page_fullscreen.is_some();
        let layout = (tabs[active_tab].id, width, height, settings_panel.is_some(), immersive);
        if panel_layout != Some(layout) {
            let _ = toolbar.set_visible(!immersive);
            if let Some(panel) = tab_panel.as_ref() { let _ = panel.set_visible(!immersive && tab_panel_visible); }
            let content_width = if settings_panel.is_some() {
                width.saturating_sub(browser::settings_panel_width(width))
            } else {
                width
            };
            let bounds = if page_fullscreen.is_some() {
                browser::page_fullscreen_bounds(&window)
            } else if focus_active {
                let size = window.inner_size();
                browser::focus_bounds(size.width, size.height)
            } else {
                browser::page_bounds(content_width, height)
            };
            let _ = tabs[active_tab].view().set_bounds(bounds);
            if let Some(panel) = settings_panel.as_ref() {
                let _ = panel.set_bounds(browser::settings_panel_bounds(width, height));
            }
            panel_layout = Some(layout);
        }
        if focus_fullscreen_view {
            focus_fullscreen_view = false;
            if page_fullscreen.is_some() {
                let _ = tabs[active_tab].view().focus();
                if let Some(panel) = fullscreen_controls.as_ref() {
                    browser::raise_fullscreen_controls(panel);
                }
            }
        }
        if session_may_have_changed {
        let session = (
            active_tab,
            tabs.iter()
                .skip(1)
                .map(|tab| {
                    let address = if crate::history::valid_url(&tab.address)
                        && (!preferences.save_history || private_tabs.contains(&tab.id)) {
                        browser::NEW_TAB_ADDRESS.to_owned()
                    } else { tab.address.clone() };
                    (address, !tab.sleep_when_inactive)
                })
                .collect::<Vec<_>>(),
        );
        if last_session.as_ref() != Some(&session) {
            match crate::state::save_session(session.0, &session.1) {
                Ok(()) => last_session = Some(session),
                Err(error) => eprintln!("Could not save session: {error}"),
            }
        }
        }
        if !matches!(*control_flow, ControlFlow::Exit) {
            let deadline = pending_sleeps
                .iter()
                .map(|(_, deadline)| *deadline)
                .min()
                .map_or(next_resource_sample, |sleep| sleep.min(next_resource_sample));
            let deadline = [controls_until, next_player_poll].into_iter().flatten()
                .fold(deadline, |a, b| a.min(b));
            let deadline = next_awake.map_or(deadline, |awake| deadline.min(awake));
            let deadline = next_warm.map_or(deadline, |warm| deadline.min(warm));
            *control_flow = ControlFlow::WaitUntil(deadline);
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
    if address == browser::NEW_TAB_ADDRESS
        || address == browser::SETTINGS_ADDRESS
        || address == browser::HISTORY_ADDRESS
    {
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
        tab.view = Some(view);
        tab.recreated_history = true;
        let _ = tab.view().set_visible(true);
        tab.title = if address == browser::SETTINGS_ADDRESS {
            "Ayarlar"
        } else if address == browser::HISTORY_ADDRESS {
            "Geçmiş"
        } else {
            "Yeni Sekme"
        }
        .to_owned();
    } else if !tab.recreated_history
        && !tab.address.starts_with("elite://")
        && tab.address != "about:blank"
    {
        browser::run_page_action(&tab.view(), if direction < 0 { "back" } else { "forward" });
    } else if tab.view().load_url(&address).is_err() {
        return;
    }
    tab.history_index = index;
    tab.address = address;
    tab.awaiting_location = !tab.address.starts_with("elite://");
    tab.icon.clear();
}

fn refresh_history_views(tabs: &[Tab], visits: &[crate::history::Entry]) {
    let encoded = crate::history::encoded(visits);
    for tab in tabs
        .iter()
        .filter(|tab| tab.address == browser::HISTORY_ADDRESS)
    {
        if let Some(view) = tab.view.as_ref() {
            let _ = view.evaluate_script(&format!("window.setHistory?.('{encoded}')"));
        }
    }
}

fn raise_collapsed_tab_panel(mode: crate::state::TabMode, collapsed: bool, panel: &Option<WebView>) {
    if mode == crate::state::TabMode::Vertical && collapsed {
        if let Some(panel) = panel {
            browser::raise_fullscreen_controls(panel);
        }
    }
}

fn update_toolbar(toolbar: &WebView, tabs: &[Tab], active_tab: usize, tab_panel: &Option<WebView>) {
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
    let heap_limit = tabs[active_tab]
        .heap_limit
        .map_or_else(|| "null".to_owned(), |v| v.to_string());
    let script = format!(
        "window.renderTabs([{names}], {active_tab}); window.setAddress('{address}'); window.setMemory({memory}, {process_memory}, {heap_limit});"
    );
    let _ = toolbar.evaluate_script(&script);
    if let Some(panel) = tab_panel.as_ref() {
        let _ = panel.evaluate_script(&format!("window.setTabs?.([{names}], {active_tab})"));
    }
}

fn sync_toolbar_address(toolbar: &WebView, address: &str) {
    let address = js_string(address);
    let _ = toolbar.evaluate_script(&format!("window.setAddress?.('{address}', true)"));
}

fn deactivate_tab(tab: &mut Tab, pending_sleeps: &mut Vec<(usize, Instant)>) {
    if tab.id == 0 && !tab.internal_interacted {
        pending_sleeps.retain(|(tab_id, _)| *tab_id != tab.id);
        tab.view = None;
        tab.suspended = false;
        return;
    }
    if tab.sleep_when_inactive {
        schedule_tab_sleep(tab, pending_sleeps);
    } else {
        browser::resume_page(&tab.view());
        keep_awake_background(tab);
    }
}

fn can_discard_new_tab(address: &str, history_len: usize, keep_awake: bool) -> bool {
    address == browser::NEW_TAB_ADDRESS && history_len == 1 && !keep_awake
}

fn schedule_tab_sleep(tab: &mut Tab, pending_sleeps: &mut Vec<(usize, Instant)>) {
    pending_sleeps.retain(|(tab_id, _)| *tab_id != tab.id);
    // A pristine internal new-tab page has no external state to preserve.
    if !tab.internal_interacted
        && can_discard_new_tab(&tab.address, tab.history.len(), !tab.sleep_when_inactive)
    {
        tab.view = None;
        tab.sleep_pending = false;
        tab.suspended = true;
        return;
    }
    if let Some(view) = tab.view.as_ref() {
        browser::suspend_page(view);
    }
    tab.sleep_pending = false;
    tab.suspended = true;
    if tab.discard_eligible && tab.sleep_when_inactive && tab.view.is_some() {
        pending_sleeps.push((tab.id, Instant::now() + discard_delay()));
    }
}

fn discard_delay() -> Duration {
    #[cfg(feature = "benchmark")]
    if std::env::var_os("ELITE_BENCHMARK_LOG").is_some() {
        if let Some(seconds) = std::env::var("ELITE_BENCHMARK_DISCARD_SECONDS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|n| (1..=300).contains(n))
        {
            return Duration::from_secs(seconds);
        }
    }
    Duration::from_secs(300)
}

fn keep_awake_background(tab: &Tab) {
    // Keep the page running without rendering an offscreen surface.
    browser::background_running_page(tab.view());
}

fn ensure_tab_view(
    tab: &mut Tab,
    window: &Window,
    proxy: &tao::event_loop::EventLoopProxy<UserEvent>,
) -> bool {
    if tab.view.is_none() {
        #[cfg(feature = "benchmark")]
        if tab.recreated_history {
            crate::benchmark::record(&format!("recreating-tab-{}", tab.id), Instant::now());
        }
        let (width, height) = window_size(window);
        let Ok(view) = browser::create_page(
            window,
            proxy.clone(),
            tab.id,
            &tab.address,
            browser::page_bounds(width, height),
        ) else {
            return false;
        };
        tab.view = Some(view);
        tab.suspended = false;
    }
    true
}

fn activate_tab(
    tab: &mut Tab,
    window: &Window,
    proxy: &tao::event_loop::EventLoopProxy<UserEvent>,
    pending_sleeps: &mut Vec<(usize, Instant)>,
) -> bool {
    if !ensure_tab_view(tab, window, proxy) {
        return false;
    }
    let (width, height) = window_size(window);
    pending_sleeps.retain(|(tab_id, _)| *tab_id != tab.id);
    tab.sleep_pending = false;
    if tab.suspended {
        browser::resume_page(&tab.view());
        tab.suspended = false;
    } else {
        browser::normal_memory_target(tab.view());
    }
    if tab.address == browser::NEW_TAB_ADDRESS {
        sync_shortcuts(tab);
    }
    let _ = tab.view().set_bounds(browser::page_bounds(width, height));
    let _ = tab.view().set_visible(true);
    let prefs = crate::state::preferences();
    let _ = tab.view().evaluate_script(&format!(
        "window.__eliteSetNavigationOptions?.({},{});",
        prefs.focus_tunnel, prefs.gesture_navigation
    ));
    let _ = tab.view().evaluate_script("window.__eliteReportMemory?.()");
    true
}

fn is_web_address(address: &str) -> bool {
    address.starts_with("https://") || address.starts_with("http://")
}

fn update_navigation_options(tabs: &[Tab], prefs: crate::state::Preferences) {
    let script = navigation_options_script(prefs);
    for tab in tabs {
        if let Some(view) = tab.view.as_ref() {
            let _ = view.evaluate_script(&script);
        }
    }
}

fn navigation_options_script(prefs: crate::state::Preferences) -> String {
    format!(
        "window.__eliteSetNavigationOptions?.({},{});",
        prefs.focus_tunnel, prefs.gesture_navigation
    )
}

fn sync_shortcuts(tab: &Tab) {
    let encoded = crate::shortcuts::base64(crate::shortcuts::load().as_bytes());
    let _ = tab
        .view()
        .evaluate_script(&format!("window.setShortcuts?.('{encoded}')"));
}

fn resource_panel_script(sample: &crate::resources::Sample, tab: &Tab) -> String {
    let used = tab
        .memory_bytes
        .map_or_else(|| "null".to_owned(), |v| v.to_string());
    let limit = tab
        .heap_limit
        .map_or_else(|| "null".to_owned(), |v| v.to_string());
    format!(
        "{};window.setActiveMemory?.({used},{limit});",
        sample.script()
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pristine_sleepable_internal_tabs_are_discarded() {
        assert!(can_discard_new_tab(browser::NEW_TAB_ADDRESS, 1, false));
        assert!(!can_discard_new_tab(browser::NEW_TAB_ADDRESS, 1, true));
        assert!(!can_discard_new_tab(browser::NEW_TAB_ADDRESS, 2, false));
        assert!(!can_discard_new_tab("https://example.com", 1, false));
    }

    #[test]
    fn history_reuses_entries_and_truncates_forward_history() {
        let mut tab = Tab {
            id: 1,
            title: String::new(),
            address: "b".into(),
            history: vec!["a".into(), "b".into(), "c".into()],
            history_index: 1,
            awaiting_location: false,
            icon: String::new(),
            sleep_when_inactive: true,
            internal_interacted: false,
            discard_eligible: false,
            recreated_history: false,
            sleep_pending: false,
            suspended: false,
            created_at: Instant::now(),
            ready_logged: false,
            memory_bytes: None,
            heap_limit: None,
            process_memory_bytes: None,
            process_memory_requested_at: None,
            view: None,
        };
        tab.record_address("a");
        assert_eq!(tab.history_index, 0);
        tab.record_address("b");
        assert_eq!(tab.history_index, 1);
        tab.record_address("d");
        assert_eq!(tab.history, ["a", "b", "d"]);
        assert_eq!(tab.history_index, 2);
    }
}
