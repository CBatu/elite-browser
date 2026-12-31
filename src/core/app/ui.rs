use super::*;

pub(super) fn update_toolbar(
    toolbar: &WebView,
    tabs: &[Tab],
    active_tab: usize,
    tab_panel: &Option<WebView>,
) {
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

pub(super) fn sync_toolbar_address(toolbar: &WebView, address: &str) {
    let address = js_string(address);
    let _ = toolbar.evaluate_script(&format!("window.setAddress?.('{address}', true)"));
}

pub(super) fn resource_panel_script(sample: &crate::resources::Sample, tab: &Tab) -> String {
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
