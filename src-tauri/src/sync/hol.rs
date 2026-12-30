use std::collections::HashMap;

use chrono::NaiveDate;

use crate::domain::{Schedule, TodoKind};
use crate::sync::ExternalTodo;

/// Decodes raw bytes from HTTP or local files, handling UTF-16 LE/BE BOM
/// (commonly produced by Microsoft Outlook `.hol` files on Windows) and UTF-8 BOM.
pub fn decode_text_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(slice).into_owned()
}

/// Heuristic detector for whether a fetched calendar feed is Outlook `.hol` format.
pub fn looks_like_hol(url: &str, text: &str) -> bool {
    let url_path = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    if url_path.ends_with(".hol") {
        return true;
    }
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.contains("BEGIN:VCALENDAR") {
        return false;
    }
    // Check if the first ~30 non-empty lines contain a [Section] header or a Title,YYYY/MM/DD line
    let mut checked = 0usize;
    for raw_line in trimmed.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        checked += 1;
        if parse_section_header(line).is_some() || parse_hol_event_line(line).is_some() {
            return true;
        }
        if checked >= 30 {
            break;
        }
    }
    false
}

/// Parses Microsoft Outlook `.hol` holiday text into all-day `ExternalTodo` items.
///
/// Supported syntax:
/// ```text
/// [China] 2
/// New Year's Day,2026/01/01
/// National Day,2026/10/01,2026/10/07
/// ```
pub fn parse_hol_to_todos(raw: &str) -> Vec<ExternalTodo> {
    let text = raw.trim_start_matches('\u{feff}');
    let mut current_section = String::new();
    let mut seen_counts: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        if let Some(section) = parse_section_header(line) {
            current_section = section;
            continue;
        }

        let Some((title, start_date, end_date)) = parse_hol_event_line(line) else {
            continue;
        };

        let start_str = start_date.format("%Y-%m-%d").to_string();
        let end_str = end_date.format("%Y-%m-%d").to_string();

        let base_key = format!("hol:{}:{}:{}", current_section, start_str, title);
        let count = seen_counts.entry(base_key.clone()).or_insert(0);
        *count += 1;
        let external_id = if *count == 1 {
            base_key
        } else {
            format!("{}#{}", base_key, *count)
        };

        out.push(ExternalTodo {
            external_id,
            title,
            notes: current_section.clone(),
            match_body: String::new(),
            link: String::new(),
            links: Vec::new(),
            kind: TodoKind::Task,
            schedule: Schedule::AllDay {
                start_date: start_str,
                end_date: end_str,
            },
            important: None,
            urgent: None,
        });
    }

    out
}

fn parse_section_header(line: &str) -> Option<String> {
    if !line.starts_with('[') {
        return None;
    }
    let close_idx = line.find(']')?;
    let name = line[1..close_idx].trim();
    if name.is_empty() {
        return None;
    }
    // Remainder after ']' is typically empty or an integer item count (e.g. `[China] 25`)
    let rest = line[close_idx + 1..].trim();
    if !rest.is_empty() && !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(name.to_string())
}

fn parse_hol_date(raw: &str) -> Option<NaiveDate> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        return NaiveDate::parse_from_str(s, "%Y%m%d").ok();
    }
    let sep = if s.contains('/') {
        '/'
    } else if s.contains('-') {
        '-'
    } else if s.contains('.') {
        '.'
    } else {
        return None;
    };
    let mut parts = s.split(sep);
    let y: i32 = parts.next()?.trim().parse().ok()?;
    let m: u32 = parts.next()?.trim().parse().ok()?;
    let d: u32 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() || !(1900..=2200).contains(&y) {
        return None;
    }
    NaiveDate::from_ymd_opt(y, m, d)
}

fn parse_hol_event_line(line: &str) -> Option<(String, NaiveDate, NaiveDate)> {
    let mut parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() < 2 {
        return None;
    }

    // Some Outlook .hol files append an optional numeric calendar-type ID after the date
    // (e.g., `Holiday,2026/01/01,1`). Strip that trailing integer if the preceding field is a date.
    if parts.len() >= 3
        && !parts.last()?.is_empty()
        && parts.last()?.bytes().all(|b| b.is_ascii_digit())
        && parts.last()?.len() <= 2
        && parse_hol_date(parts[parts.len() - 2]).is_some()
    {
        parts.pop();
    }

    let last_date = parse_hol_date(parts.last()?)?;
    parts.pop();

    let (start_date, end_date) = if parts.len() >= 2 {
        if let Some(prev_date) = parse_hol_date(parts.last()?) {
            parts.pop();
            if last_date >= prev_date {
                (prev_date, last_date)
            } else {
                (last_date, prev_date)
            }
        } else {
            (last_date, last_date)
        }
    } else {
        (last_date, last_date)
    };

    let title = parts.join(", ").trim().to_string();
    if title.is_empty() {
        return None;
    }

    Some((title, start_date, end_date))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_outlook_hol_sections_single_and_multiday_and_commas() {
        let hol = "\u{feff}# Outlook Holiday File\n\
[中国法定节假日] 4\n\
元旦,2026/1/1\n\
春节假期,2026/02/17,2026/02/23\n\
调休, 上班,2026-02-14\n\
清明节,2026/04/05,1\n\
\n\
[United States]\n\
Independence Day,2026.07.04\n\
Independence Day,2026/07/04\n";

        assert!(looks_like_hol("https://example.com/holidays.hol", hol));
        assert!(looks_like_hol("https://example.com/feed", hol));
        assert!(!looks_like_hol(
            "https://example.com/cal.ics",
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR"
        ));

        let items = parse_hol_to_todos(hol);
        assert_eq!(items.len(), 6);

        assert_eq!(items[0].title, "元旦");
        assert_eq!(items[0].notes, "中国法定节假日");
        assert_eq!(
            items[0].schedule,
            Schedule::AllDay {
                start_date: "2026-01-01".into(),
                end_date: "2026-01-01".into(),
            }
        );

        assert_eq!(items[1].title, "春节假期");
        assert_eq!(
            items[1].schedule,
            Schedule::AllDay {
                start_date: "2026-02-17".into(),
                end_date: "2026-02-23".into(),
            }
        );

        assert_eq!(items[2].title, "调休, 上班");
        assert_eq!(
            items[2].schedule,
            Schedule::AllDay {
                start_date: "2026-02-14".into(),
                end_date: "2026-02-14".into(),
            }
        );

        assert_eq!(items[3].title, "清明节");
        assert_eq!(
            items[3].schedule,
            Schedule::AllDay {
                start_date: "2026-04-05".into(),
                end_date: "2026-04-05".into(),
            }
        );

        // Duplicate entries in same section get unique deterministic external_ids
        assert_eq!(items[4].external_id, "hol:United States:2026-07-04:Independence Day");
        assert_eq!(items[5].external_id, "hol:United States:2026-07-04:Independence Day#2");
    }

    #[test]
    fn decodes_utf16_le_outlook_hol_bytes() {
        let sample = "[China] 1\r\n元旦,2026/01/01\r\n";
        let mut bytes = vec![0xFFu8, 0xFEu8];
        for unit in sample.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let decoded = decode_text_bytes(&bytes);
        let items = parse_hol_to_todos(&decoded);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "元旦");
    }
}
