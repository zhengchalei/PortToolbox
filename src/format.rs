pub fn human_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.1}G", b / GB)
    } else if b >= MB {
        format!("{:.1}M", b / MB)
    } else if b >= KB {
        format!("{:.1}K", b / KB)
    } else {
        format!("{bytes}B")
    }
}

pub fn fuzzy_match(filter: &str, port: u16, process: &str) -> bool {
    if filter.trim().is_empty() {
        return true;
    }
    let f = filter.trim().to_ascii_lowercase();
    let p = process.to_ascii_lowercase();
    p.contains(&f) || port.to_string().contains(&f)
}

