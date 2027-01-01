use super::toolbar::resolve_address;
use super::{HISTORY_ADDRESS, NEW_TAB_ADDRESS, SETTINGS_ADDRESS, UserEvent, localized_html};
use tao::{event_loop::EventLoopProxy, window::Window};
#[cfg(target_os = "windows")]
use webview2_com::{
    AcceleratorKeyPressedEventHandler, ClearBrowsingDataCompletedHandler,
    ContainsFullScreenElementChangedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY, ICoreWebView2_13, ICoreWebView2Profile2,
    },
};
#[cfg(target_os = "windows")]
use windows::core::Interface;
use wry::Rect;
#[cfg(target_os = "windows")]
use wry::WebViewExtWindows;
use wry::{WebView, WebViewBuilder};

pub fn create_page(
    window: &Window,
    proxy: EventLoopProxy<UserEvent>,
    tab_id: usize,
    address: &str,
    bounds: Rect,
) -> wry::Result<WebView> {
    let title_proxy = proxy.clone();
    let load_proxy = proxy.clone();
    let navigation_proxy = proxy.clone();
    let popup_proxy = proxy.clone();
    #[cfg(target_os = "windows")]
    let download_proxy = proxy.clone();
    #[cfg(target_os = "windows")]
    let fullscreen_proxy = proxy.clone();
    #[cfg(target_os = "windows")]
    let escape_proxy = proxy.clone();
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
        .with_visible(false)
        .with_transparent(address == SETTINGS_ADDRESS)
        .with_background_color(if address == SETTINGS_ADDRESS {
            (17, 17, 17, 0)
        } else if address == NEW_TAB_ADDRESS
            && crate::state::preferences().theme == crate::state::Theme::Light
        {
            (237, 240, 243, 255)
        } else {
            (17, 17, 17, 255)
        });
    let is_new_tab = address == NEW_TAB_ADDRESS;
    let page = if address == HISTORY_ADDRESS {
        page.with_html(
            localized_html(include_str!("../../ui/history_page.html"))
                .replace("__ELITE_TOKEN__", &shortcut_token)
                .replace(
                    "__SAVE_HISTORY__",
                    if crate::state::preferences().save_history {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__HISTORY_DATA__",
                    &crate::history::encoded(&crate::history::load()),
                ),
        )
    } else if address == SETTINGS_ADDRESS {
        let prefs = crate::state::preferences();
        page.with_html(
            localized_html(include_str!("../../ui/settings.html"))
                .replace("__ELITE_TOKEN__", &shortcut_token)
                .replace(
                    "__CLOSE_SHORTCUT__",
                    if prefs.close_all_shortcut {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__CUSTOMIZE_TOOLBAR__",
                    if prefs.customize_toolbar {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__SAVE_HISTORY__",
                    if prefs.save_history { "true" } else { "false" },
                )
                .replace(
                    "__HISTORY_DATA__",
                    &crate::history::encoded(&crate::history::load()),
                )
                .replace(
                    "__FOCUS_TUNNEL__",
                    if prefs.focus_tunnel { "true" } else { "false" },
                )
                .replace(
                    "__GESTURE_NAVIGATION__",
                    if prefs.gesture_navigation {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace(
                    "__SHOW_ADD__",
                    if prefs.show_add { "true" } else { "false" },
                ),
        )
    } else if is_new_tab {
        static BACKGROUND: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let background = BACKGROUND
            .get_or_init(|| crate::shortcuts::base64(include_bytes!("../../../assets/bg1.jpeg")));
        static BACKGROUND_UNDERW2: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        static BACKGROUND_STP: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        static BACKGROUND_SUND: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let underw2 = BACKGROUND_UNDERW2
            .get_or_init(|| crate::shortcuts::base64(include_bytes!("../../../assets/underw2_home.jpg")));
        let stp = BACKGROUND_STP
            .get_or_init(|| crate::shortcuts::base64(include_bytes!("../../../assets/stp.jpeg")));
        let sund = BACKGROUND_SUND
            .get_or_init(|| crate::shortcuts::base64(include_bytes!("../../../assets/sund_home.jpg")));
        let shortcuts = crate::shortcuts::base64(crate::shortcuts::load().as_bytes());
        page.with_html(
            localized_html(include_str!("../../ui/newtab.html"))
                .replace("__ELITE_TOKEN__", &shortcut_token)
                .replace("__BACKGROUND__", background)
                .replace("__BACKGROUND_UNDERW2__", underw2)
                .replace("__BACKGROUND_STP__", stp)
                .replace("__BACKGROUND_SUND__", sund)
                .replace("__THEME_COLOR__", &crate::state::theme_color())
                .replace("__HOME_BACKGROUND__", &crate::state::home_background())
                .replace(
                    "__SHOW_ADD__",
                    if crate::state::preferences().show_add {
                        "true"
                    } else {
                        "false"
                    },
                )
                .replace("__SHORTCUTS__", &shortcuts),
        )
    } else {
        page.with_url(address)
    };
    let view = page
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, wry::PageLoadEvent::Finished) && crate::history::valid_url(&url) {
                let _ = load_proxy.send_event(UserEvent::PageLoadFinished(tab_id));
            }
        })
        .with_initialization_script(&shortcut_script)
        .with_ipc_handler(move |request| {
            let Some(action) = request.body().strip_prefix(&format!("{shortcut_token}|")) else {
                return;
            };
            if let Some(theme) = action
                .strip_prefix("theme:")
                .and_then(crate::state::Theme::parse)
            {
                let _ = shortcut_proxy.send_event(UserEvent::SetTheme(theme));
                return;
            }
            if is_new_tab && let Some(color) = action.strip_prefix("theme-color:").filter(|value| crate::state::valid_theme_color(value)) {
                let _ = shortcut_proxy.send_event(UserEvent::SetThemeColor(color.to_owned()));
                return;
            }
            if is_new_tab && let Some(value) = action.strip_prefix("home-background:").filter(|value| crate::state::valid_home_background(value)) {
                let _ = shortcut_proxy.send_event(UserEvent::SetHomeBackground(value.to_owned()));
                return;
            }
            if let Some(value) = action.strip_prefix("save-history:") {
                let _ = shortcut_proxy.send_event(UserEvent::SetSaveHistory(value == "1"));
                return;
            }
            if action == "clear-history" {
                let _ = shortcut_proxy.send_event(UserEvent::ClearHistory(tab_id));
                return;
            }
            if let Some(value) = action.strip_prefix("delete-history:") {
                if let Some((visited, url)) = value.split_once(':')
                    && let Ok(visited) = visited.parse::<u64>()
                    && let Some(url) = crate::history::decode(url)
                    && crate::history::valid_url(&url)
                {
                    let _ = shortcut_proxy.send_event(UserEvent::DeleteHistory {
                        tab_id,
                        url,
                        visited,
                    });
                }
                return;
            }
            if action == "open-history-page" {
                let _ = shortcut_proxy.send_event(UserEvent::OpenHistoryPage);
                return;
            }
            if let Some(index) = action
                .strip_prefix("open-history:")
                .and_then(|s| s.parse().ok())
            {
                let _ = shortcut_proxy.send_event(UserEvent::OpenHistory(index));
                return;
            }
            if let Some(value) = action.strip_prefix("discard:") {
                if value == "0" || value == "1" {
                    let _ = shortcut_proxy
                        .send_event(UserEvent::PageDiscardEligibility(tab_id, value == "1"));
                }
                return;
            }
            if action == "internal-interaction" && is_new_tab {
                let _ = shortcut_proxy.send_event(UserEvent::InternalTabInteracted(tab_id));
                return;
            }
            if let Some(value) = action.strip_prefix("save-shortcuts:") {
                if is_new_tab {
                    let _ =
                        shortcut_proxy.send_event(UserEvent::ShortcutsChanged(value.to_owned()));
                }
                return;
            }
            let event = if let Some(mode) = action
                .strip_prefix("tab-mode:")
                .and_then(crate::state::TabMode::parse)
            {
                Some(UserEvent::SetTabMode(mode))
            } else if let Some(language) = action
                .strip_prefix("language:")
                .and_then(crate::state::Language::parse)
            {
                Some(UserEvent::SetLanguage(language))
            } else if let Some(value) = action.strip_prefix("show-add:") {
                Some(UserEvent::SetShowAdd(value == "1"))
            } else if let Some(value) = action.strip_prefix("close-all-setting:") {
                Some(UserEvent::SetCloseAllShortcut(value == "1"))
            } else if let Some(value) = action.strip_prefix("customize-toolbar:") {
                Some(UserEvent::SetToolbarCustomization(value == "1"))
            } else if let Some(address) = action
                .strip_prefix("background-tab:")
                .filter(|s| crate::history::valid_url(s))
            {
                Some(UserEvent::NewBackgroundTab(address.to_owned()))
            } else if let Some(value) = action.strip_prefix("focus-setting:") {
                Some(UserEvent::SetFocusTunnel(value == "1"))
            } else if let Some(value) = action.strip_prefix("gesture-setting:") {
                Some(UserEvent::SetGestureNavigation(value == "1"))
            } else if action == "focus-tunnel" {
                Some(UserEvent::ToggleFocusTunnel)
            } else if action == "panel-toggle" {
                Some(UserEvent::TabPanelToggle)
            } else if action == "fullscreen-exit" {
                Some(UserEvent::FullscreenControl("action:exit".to_owned()))
            } else if action == "fullscreen-activity" {
                Some(UserEvent::FullscreenActivity)
            } else if action == "navigation-options-ready" {
                Some(UserEvent::NavigationOptionsReady { tab_id })
            } else if action == "close-panel" {
                Some(UserEvent::CloseSettingsPanel)
            } else if action == "clear-browsing-data" {
                Some(UserEvent::ClearBrowsingData { tab_id })
            } else if let Some(icon) = action.strip_prefix("icon:") {
                if icon.starts_with("https://")
                    || icon.starts_with("http://")
                    || icon.starts_with("data:image/")
                {
                    Some(UserEvent::IconChanged {
                        tab_id,
                        icon: icon.to_owned(),
                    })
                } else {
                    None
                }
            } else if let Some(address) = action.strip_prefix("location:") {
                if address.starts_with("https://") || address.starts_with("http://") {
                    Some(UserEvent::AddressChanged {
                        tab_id,
                        address: address.to_owned(),
                    })
                } else {
                    None
                }
            } else if let Some(address) = action.strip_prefix("navigate:") {
                Some(UserEvent::Navigate(resolve_address(address)))
            } else if let Some((bytes, limit)) = action.strip_prefix("memory:").and_then(|value| {
                let (used, limit) = value.split_once(':').unwrap_or((value, ""));
                Some((used.parse::<u64>().ok()?, limit.parse::<u64>().ok()))
            }) {
                Some(UserEvent::MemoryUpdate {
                    tab_id,
                    bytes,
                    limit,
                })
            } else {
                match action {
                    "focus" => Some(UserEvent::FocusAddress),
                    "new" => Some(UserEvent::NewTab(NEW_TAB_ADDRESS.to_owned())),
                    "close" => Some(UserEvent::CloseTab(usize::MAX)),
                    "close-all" => Some(UserEvent::CloseAllTabs),
                    "panel-toggle" => Some(UserEvent::TabPanelToggle),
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
            if address.starts_with("https://") || address.starts_with("http://") {
                let _ = navigation_proxy.send_event(UserEvent::NavigationStarted {
                    tab_id,
                    address: address.to_owned(),
                });
            }
            true
        })
        .with_new_window_req_handler(move |address| {
            if address.starts_with("https://") || address.starts_with("http://") {
                let _ = popup_proxy.send_event(UserEvent::NewBackgroundTab(address));
            }
            false
        })
        .with_document_title_changed_handler({
            move |title| {
                let _ = title_proxy.send_event(UserEvent::TitleChanged { tab_id, title });
            }
        })
        .build_as_child(window)?;
    #[cfg(target_os = "windows")]
    super::downloads::install_download_handler(&view, download_proxy);
    #[cfg(target_os = "windows")]
    {
        let escape_handler =
            AcceleratorKeyPressedEventHandler::create(Box::new(move |controller, args| {
                if let (Some(controller), Some(args)) = (controller, args) {
                    let mut key = 0;
                    let mut fullscreen = windows::Win32::Foundation::BOOL(0);
                    if unsafe { args.VirtualKey(&mut key) }.is_ok() && key == 0x1B {
                        if let Ok(core) = unsafe { controller.CoreWebView2() } {
                            if unsafe { core.ContainsFullScreenElement(&mut fullscreen) }.is_ok()
                                && fullscreen.as_bool()
                            {
                                let _ = unsafe { args.SetHandled(true) };
                                let _ = escape_proxy.send_event(UserEvent::FullscreenControl(
                                    "action:exit".to_owned(),
                                ));
                            }
                        }
                    }
                }
                Ok(())
            }));
        let mut escape_token = Default::default();
        let _ = unsafe {
            view.controller()
                .add_AcceleratorKeyPressed(&escape_handler, &mut escape_token)
        };
        if let Ok(core) = unsafe { view.controller().CoreWebView2() } {
            let handler =
                ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(core) = sender {
                        let mut contains = windows::Win32::Foundation::BOOL(0);
                        if unsafe { core.ContainsFullScreenElement(&mut contains) }.is_ok() {
                            let _ = fullscreen_proxy.send_event(UserEvent::PageFullscreen {
                                tab_id,
                                enabled: contains.as_bool(),
                            });
                        }
                    }
                    Ok(())
                }));
            let mut token = Default::default();
            let _ = unsafe { core.add_ContainsFullScreenElementChanged(&handler, &mut token) };
        }
    }
    Ok(view)
}

fn shortcut_script(token: &str) -> String {
    let preferences = crate::state::preferences();
    let link_menu =
        include_str!("../../ui/link_menu.js").replace("__LANGUAGE__", preferences.language.code());
    let focus_enabled = preferences.focus_tunnel;
    let gesture_enabled = preferences.gesture_navigation;
    let close_shortcut = preferences.close_all_shortcut;
    let floating_tabs = preferences.tab_mode == crate::state::TabMode::Floating;
    format!(
        r#"(() => {{
  if (window.top !== window) return;
  const token = '{token}';
  window.__eliteFullscreenActivity = () => {{
    if (window.ipc) window.ipc.postMessage(token + '|fullscreen-activity');
  }};
  let focusEnabled = {focus_enabled}, gestureEnabled = {gesture_enabled}, floatingTabs = {floating_tabs};
  let closeShortcut = {close_shortcut};
  window.__eliteSetTabMode = mode => {{ floatingTabs = mode === 'floating'; }};
  window.__eliteSetCloseAllShortcut = value => {{ closeShortcut = !!value; }};
  window.__eliteSetNavigationOptions = (focus, gesture) => {{
    focusEnabled = !!focus; gestureEnabled = !!gesture;
  }};
  const reportMemory = () => {{
    const bytes = window.performance && performance.memory && performance.memory.usedJSHeapSize;
    const limit = window.performance && performance.memory && performance.memory.jsHeapSizeLimit;
    if (Number.isFinite(bytes) && window.ipc) window.ipc.postMessage(token + '|memory:' + Math.round(bytes) + ':' + (Number.isFinite(limit) ? Math.round(limit) : ''));
  }};
  window.__eliteReportMemory = reportMemory;
  let discardReported = false, interacted = false, mediaObserver = null;
  const reportDiscard = eligible => {{
    if (window.ipc) window.ipc.postMessage(token + '|discard:' + (eligible ? '1' : '0'));
  }};
  const protectPage = event => {{
    if (!event.isTrusted && event.type !== 'play') return;
    interacted = true;
    for (const type of protectionEvents) window.removeEventListener(type, protectPage, true);
    if (discardReported) {{
      reportDiscard(false); discardReported = false;
      mediaObserver?.disconnect(); mediaObserver = null;
    }}
  }};
  const protectionEvents = ['pointerdown', 'keydown', 'wheel', 'input', 'play'];
  for (const type of protectionEvents)
    window.addEventListener(type, protectPage, {{ capture: true, passive: true }});
  const initializeDiscardTracking = () => {{
    if (!/^https?:$/.test(location.protocol)) return;
    const protectedSelector = 'video, audio, iframe, object, embed, [contenteditable=true]';
    const eligible = !interacted && !document.querySelector(protectedSelector);
    reportDiscard(eligible);
    discardReported = eligible;
    if (!eligible) for (const type of protectionEvents) window.removeEventListener(type, protectPage, true);
    if (eligible) {{
      mediaObserver = new MutationObserver(records => {{
        for (const record of records) for (const node of record.addedNodes) {{
          if (node.nodeType === 1 && (node.matches(protectedSelector) || node.querySelector(protectedSelector))) {{
            protectPage({{ isTrusted: true, type: 'content' }}); return;
          }}
        }}
      }});
      mediaObserver.observe(document.documentElement, {{ childList: true, subtree: true }});
    }}
  }};
  if (document.readyState === 'loading')
    window.addEventListener('DOMContentLoaded', initializeDiscardTracking, {{ once: true }});
  else initializeDiscardTracking();
  setTimeout(reportMemory, 700);
  let lastLocation = '';
  let lastIcon = '';
  const reportIcon = () => {{
    if (window.top !== window || !window.ipc) return;
    const links = document.querySelectorAll('link[rel~="icon"]');
    const icon = links.length ? links[links.length - 1].href : '';
    if (icon && icon !== lastIcon) {{
      lastIcon = icon;
      window.ipc.postMessage(token + '|icon:' + icon);
    }}
  }};
  const reportLocation = () => {{
    const locationValue = window.location.href;
    if (window.top !== window || !/^https?:/.test(locationValue) || locationValue === lastLocation || !window.ipc) return;
    lastLocation = locationValue;
    window.ipc.postMessage(token + '|location:' + locationValue);
    reportIcon();
  }};
  if (window.navigation) window.navigation.addEventListener('currententrychange', reportLocation);
  else {{
    for (const method of ['pushState', 'replaceState']) {{
      const original = history[method];
      history[method] = function(...args) {{
        const result = original.apply(this, args);
        reportLocation();
        return result;
      }};
    }}
  }}
  window.addEventListener('popstate', reportLocation);
  window.addEventListener('hashchange', reportLocation);
  window.addEventListener('DOMContentLoaded', reportLocation);
  window.addEventListener('DOMContentLoaded', reportIcon);
  window.addEventListener('DOMContentLoaded', () => {{
    if (window.ipc) window.ipc.postMessage(token + '|navigation-options-ready');
  }});
  reportLocation();
  const sideButton = event => event.button === 3 || event.button === 4;
  window.addEventListener('mousedown', event => {{
    if (event.isTrusted && sideButton(event)) {{ event.preventDefault(); event.stopImmediatePropagation(); }}
  }}, true);
  window.addEventListener('mouseup', event => {{
    if (!event.isTrusted || !sideButton(event)) return;
    event.preventDefault(); event.stopImmediatePropagation();
    if (gestureEnabled && window.ipc) window.ipc.postMessage(token + '|' + (event.button === 3 ? 'back' : 'forward'));
  }}, true);
  window.addEventListener('auxclick', event => {{
    if (sideButton(event)) {{ event.preventDefault(); event.stopImmediatePropagation(); }}
  }}, true);
  window.addEventListener('keydown', event => {{
    if (!event.isTrusted || !window.ipc) return;
    const key = event.key.toLowerCase();
    if (key === 'escape' && document.fullscreenElement) {{
      window.ipc.postMessage(token + '|fullscreen-exit');
      return;
    }}
    let action = '';
    const editing = event.target && (event.target.isContentEditable || event.target.closest?.('input, textarea, select'));
    if (closeShortcut && event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey && !editing && key === 'd') {{
      if (event.repeat) {{ event.preventDefault(); return; }}
      action = 'close-all';
    }} else if (focusEnabled && event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey && !editing && (key === 'f' || key === 'l') && (location.protocol === 'https:' || location.protocol === 'http:')) {{
      action = 'focus-tunnel';
    }} else if (floatingTabs && event.ctrlKey && !event.shiftKey && !event.altKey && !event.metaKey && !editing && key === 'y') {{
      action = 'panel-toggle';
    }} else if (event.ctrlKey && !event.altKey && !event.metaKey) {{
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
  {link_menu}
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

pub fn clear_browsing_data(view: &WebView, tab_id: usize, proxy: EventLoopProxy<UserEvent>) {
    clear_profile_data(view, tab_id, proxy, true);
}

pub fn clear_browser_history(view: &WebView, tab_id: usize, proxy: EventLoopProxy<UserEvent>) {
    clear_profile_data(view, tab_id, proxy, false);
}

fn clear_profile_data(view: &WebView, tab_id: usize, proxy: EventLoopProxy<UserEvent>, all: bool) {
    #[cfg(target_os = "windows")]
    {
        let start = || -> windows::core::Result<()> {
            let core = unsafe { view.controller().CoreWebView2()? };
            let core = core.cast::<ICoreWebView2_13>()?;
            let profile = unsafe { core.Profile()? }.cast::<ICoreWebView2Profile2>()?;
            let callback_proxy = proxy.clone();
            let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
                if let Err(error) = &result {
                    eprintln!("Could not clear WebView2 profile data: {error}");
                }
                let _ = callback_proxy.send_event(UserEvent::BrowsingDataCleared {
                    tab_id,
                    success: result.is_ok(),
                    all,
                });
                Ok(())
            }));
            if all {
                unsafe { profile.ClearBrowsingDataAll(&handler) }
            } else {
                unsafe {
                    profile.ClearBrowsingData(
                        COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
                        &handler,
                    )
                }
            }
        };
        if let Err(error) = start() {
            eprintln!("Could not start clearing WebView2 profile data: {error}");
            let _ = proxy.send_event(UserEvent::BrowsingDataCleared {
                tab_id,
                success: false,
                all,
            });
        }
    }
}

pub fn clear_history_since(view: &WebView, since: f64) {
    #[cfg(target_os = "windows")]
    {
        let clear = || -> windows::core::Result<()> {
            let core = unsafe { view.controller().CoreWebView2()? }.cast::<ICoreWebView2_13>()?;
            let profile = unsafe { core.Profile()? }.cast::<ICoreWebView2Profile2>()?;
            let handler = ClearBrowsingDataCompletedHandler::create(Box::new(|result| {
                if let Err(error) = result {
                    eprintln!("Could not clear unrecorded history: {error}");
                }
                Ok(())
            }));
            let end = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64()
                + 1.0;
            unsafe {
                profile.ClearBrowsingDataInTimeRange(
                    COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
                    since,
                    end,
                    &handler,
                )
            }
        };
        if let Err(error) = clear() {
            eprintln!("Could not clear unrecorded history: {error}");
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (view, since);
}
