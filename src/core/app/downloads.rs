use super::*;

pub(super) fn downloads_script(downloads: &[browser::DownloadInfo]) -> String {
    let items = downloads
        .iter()
        .map(|download| {
            let total = download
                .total
                .map_or_else(|| "null".to_owned(), |value| value.to_string());
            format!(
                "{{id:{},name:'{}',path:'{}',url:'{}',received:{},total:{total},state:{}}}",
                download.id,
                js_string(&download.name),
                js_string(&download.path),
                js_string(&download.url),
                download.received,
                download.state
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("window.setDownloads?.([{items}]);")
}

pub(super) fn upsert_download(
    downloads: &mut Vec<browser::DownloadInfo>,
    download: browser::DownloadInfo,
) -> bool {
    if let Some(existing) = downloads.iter_mut().find(|item| item.id == download.id) {
        if *existing == download {
            false
        } else {
            *existing = download;
            true
        }
    } else {
        downloads.push(download);
        downloads.sort_by_key(|item| std::cmp::Reverse(item.id));
        downloads.truncate(100);
        true
    }
}

pub(super) fn render_downloads(
    toolbar: &WebView,
    downloads: &[browser::DownloadInfo],
    panel: &Option<WebView>,
) {
    let active = downloads
        .iter()
        .filter(|download| download.state == 0)
        .count();
    let _ = toolbar.evaluate_script(&format!("window.setDownloadCount?.({active});"));
    if let Some(panel) = panel.as_ref() {
        let _ = panel.evaluate_script(&downloads_script(downloads));
    }
}

pub(super) fn js_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '\'' => escaped.push_str("\\'"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            '\u{2028}' => escaped.push_str("\\u2028"),
            '\u{2029}' => escaped.push_str("\\u2029"),
            value if (value as u32) < 0x20 => {
                escaped.push_str(&format!("\\u{:04x}", value as u32));
            }
            value => escaped.push(value),
        }
    }
    escaped
}
