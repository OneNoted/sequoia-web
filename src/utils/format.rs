/// Format a large number with commas: 133787 → "133,787"
pub fn format_number(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut result = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            result.push(',');
        }
        result.push(b as char);
    }
    result
}

/// Format large contribution XP: 23546722294761 → "23.5T"
pub fn format_xp(xp: i64) -> String {
    let abs = xp.unsigned_abs();
    if abs >= 1_000_000_000_000 {
        format!("{:.1}T", abs as f64 / 1_000_000_000_000.0)
    } else if abs >= 1_000_000_000 {
        format!("{:.1}B", abs as f64 / 1_000_000_000.0)
    } else if abs >= 1_000_000 {
        format!("{:.1}M", abs as f64 / 1_000_000.0)
    } else if abs >= 1_000 {
        format!("{:.1}K", abs as f64 / 1_000.0)
    } else {
        abs.to_string()
    }
}

/// Format an ISO 8601 date string to "Mon YYYY" or "Mon DD, YYYY"
pub fn format_date_short(iso: &str) -> String {
    // Parse just the date portion "YYYY-MM-DD..."
    if iso.len() < 10 {
        return iso.to_string();
    }
    let year = &iso[0..4];
    let month = match &iso[5..7] {
        "01" => "Jan",
        "02" => "Feb",
        "03" => "Mar",
        "04" => "Apr",
        "05" => "May",
        "06" => "Jun",
        "07" => "Jul",
        "08" => "Aug",
        "09" => "Sep",
        "10" => "Oct",
        "11" => "Nov",
        "12" => "Dec",
        _ => "???",
    };
    format!("{month} {year}")
}
