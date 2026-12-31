use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct Entry {
    pub url: String,
    pub title: String,
    pub visited: u64,
    pub icon: String,
}

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn decode(s: &str) -> Option<String> {
    if !s.is_ascii() || s.len() % 2 != 0 {
        return None;
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    String::from_utf8(bytes).ok()
}

pub fn load() -> Vec<Entry> {
    crate::state::read("visits.txt")
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('|');
            let visited = parts.next()?.parse().ok()?;
            let url = decode(parts.next()?)?;
            let title = decode(parts.next()?)?;
            let icon = parts.next().and_then(decode).unwrap_or_default();
            valid_url(&url).then_some(Entry {
                url,
                title,
                visited,
                icon,
            })
        })
        .take(500)
        .collect()
}

pub fn valid_url(url: &str) -> bool {
    url.len() <= 8192 && (url.starts_with("https://") || url.starts_with("http://"))
}

pub fn visit(entries: &mut Vec<Entry>, url: &str) -> bool {
    if !valid_url(url) || entries.first().is_some_and(|e| e.url == url) {
        return false;
    }
    let visited = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    entries.insert(
        0,
        Entry {
            url: url.to_owned(),
            title: String::new(),
            visited,
            icon: String::new(),
        },
    );
    entries.truncate(500);
    true
}

pub fn serialize(entries: &[Entry]) -> String {
    let mut data = String::new();
    for e in entries {
        data.push_str(&format!(
            "{}|{}|{}|{}\n",
            e.visited,
            encode(&e.url),
            encode(&e.title),
            encode(&e.icon)
        ));
    }
    data
}

pub fn save(entries: &[Entry]) -> std::io::Result<()> {
    crate::state::write("visits.txt", &serialize(entries))
}

pub fn without_visit(entries: &[Entry], url: &str, visited: u64) -> Option<Vec<Entry>> {
    let index = entries
        .iter()
        .position(|e| e.url == url && e.visited == visited)?;
    let mut remaining = entries.to_vec();
    remaining.remove(index);
    Some(remaining)
}

pub fn encoded(entries: &[Entry]) -> String {
    crate::shortcuts::base64(serialize(entries).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visits_are_bounded_and_deduplicated() {
        let mut entries = Vec::new();
        assert!(!visit(&mut entries, "elite://newtab"));
        assert!(visit(&mut entries, "https://example.com"));
        assert!(!visit(&mut entries, "https://example.com"));
        for i in 0..510 {
            visit(&mut entries, &format!("https://example.com/{i}"));
        }
        assert_eq!(entries.len(), 500);
        assert_eq!(decode(&encode("İstanbul")), Some("İstanbul".into()));
    }

    #[test]
    fn deleting_a_visit_preserves_other_visits() {
        let entries = vec![
            Entry {
                url: "https://example.com".into(),
                title: String::new(),
                visited: 10,
                icon: String::new(),
            },
            Entry {
                url: "https://example.com".into(),
                title: String::new(),
                visited: 20,
                icon: String::new(),
            },
        ];
        let remaining = without_visit(&entries, "https://example.com", 10).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].visited, 20);
        assert!(without_visit(&entries, "https://other.example", 10).is_none());
    }
}
