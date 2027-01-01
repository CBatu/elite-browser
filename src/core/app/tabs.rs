use super::*;

pub(super) fn window_size(window: &Window) -> (u32, u32) {
    let size = window.inner_size().to_logical::<u32>(window.scale_factor());
    (size.width, size.height)
}

pub(super) fn move_in_history(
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

pub(super) fn refresh_history_views(tabs: &[Tab], visits: &[crate::history::Entry]) {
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

pub(super) fn raise_collapsed_tab_panel(
    mode: crate::state::TabMode,
    collapsed: bool,
    panel: &Option<WebView>,
) {
    if mode == crate::state::TabMode::Vertical && collapsed {
        if let Some(panel) = panel {
            browser::raise_fullscreen_controls(panel);
        }
    }
}

pub(super) fn deactivate_tab(tab: &mut Tab, pending_sleeps: &mut Vec<(usize, Instant)>) {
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

pub(super) fn can_discard_new_tab(address: &str, history_len: usize, keep_awake: bool) -> bool {
    address == browser::NEW_TAB_ADDRESS && history_len == 1 && !keep_awake
}

pub(super) fn schedule_tab_sleep(tab: &mut Tab, pending_sleeps: &mut Vec<(usize, Instant)>) {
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

pub(super) fn discard_delay() -> Duration {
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
    // Only pages already verified as untouched and free of media/frames are
    // eligible, so reclaim their WebView after two quiet minutes.
    Duration::from_secs(120)
}

pub(super) fn keep_awake_background(tab: &Tab) {
    // Keep the page running without rendering an offscreen surface.
    browser::background_running_page(tab.view());
}

pub(super) fn ensure_tab_view(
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

pub(super) fn activate_tab(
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
        let background = crate::state::home_background();
        let _ = tab.view().evaluate_script(&format!(
            "window.setHomeBackground?.('{}', false)",
            background
        ));
        let color = crate::state::theme_color();
        let _ = tab.view().evaluate_script(&format!("window.setThemeColor?.('{}')", color));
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

pub(super) fn is_web_address(address: &str) -> bool {
    address.starts_with("https://") || address.starts_with("http://")
}

pub(super) fn update_navigation_options(tabs: &[Tab], prefs: crate::state::Preferences) {
    let script = navigation_options_script(prefs);
    for tab in tabs {
        if let Some(view) = tab.view.as_ref() {
            let _ = view.evaluate_script(&script);
        }
    }
}

pub(super) fn navigation_options_script(prefs: crate::state::Preferences) -> String {
    format!(
        "window.__eliteSetNavigationOptions?.({},{});",
        prefs.focus_tunnel, prefs.gesture_navigation
    )
}

pub(super) fn sync_shortcuts(tab: &Tab) {
    let encoded = crate::shortcuts::base64(crate::shortcuts::load().as_bytes());
    let _ = tab
        .view()
        .evaluate_script(&format!("window.setShortcuts?.('{encoded}')"));
}
