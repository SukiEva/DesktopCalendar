use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{
    DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday,
};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, ETAG, IF_NONE_MATCH};
use serde::Deserialize;

use crate::domain::{Schedule, TodoKind, TodoLink};
use crate::sync::{ExternalTodo, FetchOutcome, SourceError, SyncContext, SyncPayload, TodoSource};

#[derive(Debug, Clone, Deserialize)]
pub struct IcsConfig {
    pub url: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default = "default_poll_minutes")]
    pub poll_interval_minutes: u32,
    #[serde(default = "default_past_days")]
    pub window_past_days: i64,
    #[serde(default = "default_future_days")]
    pub window_future_days: i64,
    #[serde(default)]
    pub default_important: bool,
    #[serde(default)]
    pub default_urgent: bool,
}

const MAX_WINDOW_DAYS: i64 = 3650;

fn default_poll_minutes() -> u32 {
    15
}
fn default_past_days() -> i64 {
    7
}
fn default_future_days() -> i64 {
    90
}

pub struct IcsSource {
    pub config: IcsConfig,
}

#[async_trait]
impl TodoSource for IcsSource {
    fn source_type(&self) -> &'static str {
        "ics"
    }

    async fn fetch(&self, ctx: &SyncContext) -> Result<FetchOutcome, SourceError> {
        let mut header_map = HeaderMap::new();
        for (k, v) in &self.config.headers {
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                header_map.insert(name, val);
            }
        }
        if let Some(etag) = &ctx.etag {
            if let Ok(val) = HeaderValue::from_str(etag) {
                header_map.insert(IF_NONE_MATCH, val);
            }
        }

        let resp = ctx
            .http_client
            .get(&self.config.url)
            .headers(header_map)
            .send()
            .await?;

        if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
            return Ok(FetchOutcome {
                payload: None,
                next_etag: ctx.etag.clone(),
            });
        }
        if !resp.status().is_success() {
            return Err(SourceError::Parse(format!(
                "HTTP {} fetching ICS",
                resp.status()
            )));
        }

        let next_etag = resp
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        let bytes = resp.bytes().await?;
        let body = crate::sync::hol::decode_text_bytes(&bytes);

        let todos = if crate::sync::hol::looks_like_hol(&self.config.url, &body) {
            crate::sync::hol::parse_hol_to_todos(&body)
        } else {
            let window_start =
                ctx.now_utc - self.config.window_past_days.clamp(0, MAX_WINDOW_DAYS) * 86_400;
            let window_end =
                ctx.now_utc + self.config.window_future_days.clamp(1, MAX_WINDOW_DAYS) * 86_400;
            parse_ics_to_todos(&body, window_start, window_end)
        };

        Ok(FetchOutcome {
            payload: Some(SyncPayload::FullSnapshot(todos)),
            next_etag,
        })
    }
}

#[derive(Debug, Clone)]
enum IcsTime {
    Date(NaiveDate),
    DateTimeUtc(i64),
}

#[derive(Debug, Default)]
struct RawEvent {
    uid: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    url: Option<String>,
    status: Option<String>,
    dtstart: Option<IcsTime>,
    dtend: Option<IcsTime>,
    rrule: Option<String>,
    exdates: Vec<IcsTime>,
}

fn extract_all_http_urls(text: &str, max_count: usize) -> Vec<String> {
    let mut urls = Vec::new();
    let mut offset = 0usize;
    while offset < text.len() && urls.len() < max_count {
        let rest = &text[offset..];
        let next_https = rest.find("https://");
        let next_http = rest.find("http://");
        let (rel, prefix_len) = match (next_https, next_http) {
            (Some(a), Some(b)) => {
                if a <= b {
                    (a, 8)
                } else {
                    (b, 7)
                }
            }
            (Some(a), None) => (a, 8),
            (None, Some(b)) => (b, 7),
            (None, None) => break,
        };
        let slice = &rest[rel..];
        let end = slice
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '>' | ')' | ']' | '"' | '\'' | '<')
            })
            .unwrap_or(slice.len());
        let candidate = slice[..end].trim_end_matches(['.', ',', ';', '。', '，', '；']);
        if candidate.len() > prefix_len && !urls.iter().any(|u| u == candidate) {
            urls.push(candidate.to_string());
        }
        offset += rel + end.max(prefix_len);
    }
    urls
}

fn is_meeting_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    [
        "teams.microsoft.com",
        "zoom.us",
        "meeting.tencent.com",
        "vc.feishu.cn",
        "meetings.feishu.cn",
        "meet.google.com",
        "webex.com",
        "meeting.dingtalk.com",
    ]
    .iter()
    .any(|d| lower.contains(d))
}

fn collect_ics_links(
    ev_url: Option<&str>,
    ev_location: Option<&str>,
    notes: &str,
) -> (String, Vec<TodoLink>) {
    let mut urls: Vec<String> = Vec::new();
    let mut push_unique = |u: String| {
        if urls.len() < 8 && !urls.iter().any(|existing| existing == &u) {
            urls.push(u);
        }
    };
    if let Some(u) = ev_url {
        let trimmed = u.trim();
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            push_unique(trimmed.to_string());
        }
    }
    if let Some(loc) = ev_location {
        for u in extract_all_http_urls(loc, 8) {
            push_unique(u);
        }
    }
    for u in extract_all_http_urls(notes, 8) {
        push_unique(u);
    }
    // Promote first meeting link to index 0 as primary join link
    if let Some(pos) = urls.iter().position(|u| is_meeting_url(u)) {
        if pos > 0 {
            let meeting = urls.remove(pos);
            urls.insert(0, meeting);
        }
    }
    let links: Vec<TodoLink> = urls
        .into_iter()
        .enumerate()
        .map(|(idx, url)| TodoLink {
            label: String::new(),
            url,
            is_primary: idx == 0,
        })
        .collect();
    let primary = links.first().map(|l| l.url.clone()).unwrap_or_default();
    (primary, links)
}

/// Unfold RFC 5545 folded lines (CRLF/LF followed by space or tab).
fn unfold_lines(input: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw_line in input.replace("\r\n", "\n").split('\n') {
        if raw_line.starts_with(' ') || raw_line.starts_with('\t') {
            if let Some(last) = lines.last_mut() {
                last.push_str(&raw_line[1..]);
            }
        } else if !raw_line.is_empty() {
            lines.push(raw_line.to_string());
        }
    }
    lines
}

fn unescape_ics_text(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

fn parse_ics_time(params: &str, value: &str) -> Option<IcsTime> {
    let v = value.trim();
    if params.to_uppercase().contains("VALUE=DATE") && !params.to_uppercase().contains("VALUE=DATE-TIME")
        || v.len() == 8
    {
        return NaiveDate::parse_from_str(v, "%Y%m%d").ok().map(IcsTime::Date);
    }

    if let Some(stripped) = v.strip_suffix('Z') {
        let ndt = NaiveDateTime::parse_from_str(stripped, "%Y%m%dT%H%M%S").ok()?;
        return Some(IcsTime::DateTimeUtc(Utc.from_utc_datetime(&ndt).timestamp()));
    }

    let ndt = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
    // Floating or TZID time: fall back to local system timezone offset
    let local_dt = Local
        .from_local_datetime(&ndt)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc).timestamp())
        .unwrap_or_else(|| Utc.from_utc_datetime(&ndt).timestamp());
    Some(IcsTime::DateTimeUtc(local_dt))
}

fn parse_weekday(token: &str) -> Option<Weekday> {
    match token.trim() {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}

fn expand_rrule_timed(
    start_ts: i64,
    duration_secs: i64,
    rrule: &str,
    window_start: i64,
    window_end: i64,
) -> Vec<(i64, i64)> {
    let mut freq = "";
    let mut interval: i64 = 1;
    let mut count: Option<usize> = None;
    let mut until: Option<i64> = None;
    let mut byday: Vec<Weekday> = Vec::new();

    for part in rrule.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            match k.to_uppercase().as_str() {
                "FREQ" => freq = v,
                "INTERVAL" => interval = v.parse().unwrap_or(1).max(1),
                "COUNT" => count = v.parse().ok(),
                "UNTIL" => {
                    if let Some(IcsTime::DateTimeUtc(ts)) = parse_ics_time("", v) {
                        until = Some(ts);
                    } else if let Some(IcsTime::Date(d)) = parse_ics_time("VALUE=DATE", v) {
                        if let Some(ndt) = d.and_hms_opt(23, 59, 59) {
                            until = Some(Utc.from_utc_datetime(&ndt).timestamp());
                        }
                    }
                }
                "BYDAY" => {
                    byday = v.split(',').filter_map(parse_weekday).collect();
                }
                _ => {}
            }
        }
    }

    let Some(base_dt) = DateTime::from_timestamp(start_ts, 0) else {
        return Vec::new();
    };
    let mut results = Vec::new();
    let max_limit = until.map(|u| u.min(window_end)).unwrap_or(window_end);
    let mut emitted_total = 0usize;

    match freq.to_uppercase().as_str() {
        "DAILY" => {
            let step_secs = interval * 86_400;
            let mut cur = start_ts;
            if count.is_none() && cur + duration_secs < window_start {
                let skip = (window_start - duration_secs - cur) / step_secs;
                if skip > 0 {
                    cur = cur.saturating_add(skip * step_secs);
                }
            }
            let mut iterations = 0usize;
            while cur <= max_limit && iterations < 5000 {
                iterations += 1;
                if let Some(c) = count {
                    if emitted_total >= c {
                        break;
                    }
                }
                emitted_total += 1;
                if cur + duration_secs >= window_start && cur <= window_end {
                    results.push((cur, cur + duration_secs));
                }
                cur += step_secs;
            }
        }
        "WEEKLY" => {
            let target_days = if byday.is_empty() {
                vec![base_dt.weekday()]
            } else {
                byday
            };
            let mut week_offset = 0i64;
            if count.is_none() && start_ts + duration_secs < window_start {
                let week_step_secs = interval * 7 * 86_400;
                let skip = (window_start - duration_secs - start_ts) / week_step_secs;
                week_offset = (skip - 1).max(0);
            }
            let mut iterations = 0usize;
            while iterations < 2000 {
                iterations += 1;
                let week_start_dt = base_dt + Duration::weeks(week_offset * interval);
                let monday_offset = week_start_dt.weekday().num_days_from_monday() as i64;
                let week_monday = week_start_dt - Duration::days(monday_offset);

                let mut any_before_limit = false;
                for wd in &target_days {
                    let cand = week_monday + Duration::days(wd.num_days_from_monday() as i64);
                    let cand_ts = cand.timestamp();
                    if cand_ts < start_ts {
                        continue;
                    }
                    if cand_ts > max_limit {
                        continue;
                    }
                    any_before_limit = true;
                    if let Some(c) = count {
                        if emitted_total >= c {
                            return results;
                        }
                    }
                    emitted_total += 1;
                    if cand_ts + duration_secs >= window_start && cand_ts <= window_end {
                        results.push((cand_ts, cand_ts + duration_secs));
                    }
                }
                if !any_before_limit && week_monday.timestamp() > max_limit {
                    break;
                }
                week_offset += 1;
            }
        }
        "MONTHLY" => {
            let mut step = 0i64;
            if count.is_none() && start_ts + duration_secs < window_start {
                if let Some(win_dt) = DateTime::from_timestamp(window_start - duration_secs, 0) {
                    let month_diff = (win_dt.year() - base_dt.year()) as i64 * 12
                        + (win_dt.month0() as i64 - base_dt.month0() as i64);
                    if month_diff > 0 {
                        step = (month_diff / interval - 1).max(0);
                    }
                }
            }
            let mut iterations = 0usize;
            while iterations < 1200 {
                iterations += 1;
                let total_months = (base_dt.year() * 12 + (base_dt.month0() as i32)) + (step * interval) as i32;
                let year = total_months.div_euclid(12);
                let month = (total_months.rem_euclid(12) + 1) as u32;
                if let Some(date) = NaiveDate::from_ymd_opt(year, month, base_dt.day()) {
                    let cand_ndt = date.and_time(base_dt.time());
                    let cand_ts = Utc.from_utc_datetime(&cand_ndt).timestamp();
                    if cand_ts > max_limit {
                        break;
                    }
                    if let Some(c) = count {
                        if emitted_total >= c {
                            break;
                        }
                    }
                    emitted_total += 1;
                    if cand_ts + duration_secs >= window_start && cand_ts <= window_end {
                        results.push((cand_ts, cand_ts + duration_secs));
                    }
                }
                step += 1;
            }
        }
        "YEARLY" => {
            let mut step = 0i64;
            if count.is_none() && start_ts + duration_secs < window_start {
                if let Some(win_dt) = DateTime::from_timestamp(window_start - duration_secs, 0) {
                    let year_diff = (win_dt.year() - base_dt.year()) as i64;
                    if year_diff > 0 {
                        step = (year_diff / interval - 1).max(0);
                    }
                }
            }
            let mut iterations = 0usize;
            while iterations < 400 {
                iterations += 1;
                let year = base_dt.year() + (step * interval) as i32;
                if let Some(date) = NaiveDate::from_ymd_opt(year, base_dt.month(), base_dt.day()) {
                    let cand_ndt = date.and_time(base_dt.time());
                    let cand_ts = Utc.from_utc_datetime(&cand_ndt).timestamp();
                    if cand_ts > max_limit {
                        break;
                    }
                    if let Some(c) = count {
                        if emitted_total >= c {
                            break;
                        }
                    }
                    emitted_total += 1;
                    if cand_ts + duration_secs >= window_start && cand_ts <= window_end {
                        results.push((cand_ts, cand_ts + duration_secs));
                    }
                }
                step += 1;
            }
        }
        _ => {
            if start_ts + duration_secs >= window_start && start_ts <= window_end {
                results.push((start_ts, start_ts + duration_secs));
            }
        }
    }

    results
}

fn expand_rrule_all_day(
    start_d: NaiveDate,
    span_days: i64,
    rrule: &str,
    win_start_date: NaiveDate,
    win_end_date: NaiveDate,
) -> Vec<(NaiveDate, NaiveDate)> {
    let mut freq = "";
    let mut interval: i64 = 1;
    let mut count: Option<usize> = None;
    let mut until_date: Option<NaiveDate> = None;
    let mut byday: Vec<Weekday> = Vec::new();

    for part in rrule.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            match k.to_uppercase().as_str() {
                "FREQ" => freq = v,
                "INTERVAL" => interval = v.parse().unwrap_or(1).max(1),
                "COUNT" => count = v.parse().ok(),
                "UNTIL" => {
                    if let Some(IcsTime::Date(d)) = parse_ics_time("VALUE=DATE", v) {
                        until_date = Some(d);
                    } else if let Some(IcsTime::DateTimeUtc(ts)) = parse_ics_time("", v) {
                        if let Some(dt) = DateTime::from_timestamp(ts, 0) {
                            until_date = Some(dt.date_naive());
                        }
                    }
                }
                "BYDAY" => {
                    byday = v.split(',').filter_map(parse_weekday).collect();
                }
                _ => {}
            }
        }
    }

    let max_limit = until_date.map(|u| u.min(win_end_date)).unwrap_or(win_end_date);
    let mut results = Vec::new();
    let mut emitted_total = 0usize;

    match freq.to_uppercase().as_str() {
        "DAILY" => {
            let mut cur = start_d;
            if count.is_none() && cur + Duration::days(span_days) < win_start_date {
                let diff_days = (win_start_date - Duration::days(span_days) - cur).num_days();
                if diff_days > 0 {
                    cur += Duration::days((diff_days / interval) * interval);
                }
            }
            let mut iterations = 0usize;
            while cur <= max_limit && iterations < 5000 {
                iterations += 1;
                if let Some(c) = count {
                    if emitted_total >= c {
                        break;
                    }
                }
                emitted_total += 1;
                let end_d = cur + Duration::days(span_days);
                if end_d >= win_start_date && cur <= win_end_date {
                    results.push((cur, end_d));
                }
                cur += Duration::days(interval);
            }
        }
        "WEEKLY" => {
            let target_days = if byday.is_empty() {
                vec![start_d.weekday()]
            } else {
                byday
            };
            let mut week_offset = 0i64;
            if count.is_none() && start_d + Duration::days(span_days) < win_start_date {
                let diff_days = (win_start_date - Duration::days(span_days) - start_d).num_days();
                let skip = diff_days / (interval * 7);
                week_offset = (skip - 1).max(0);
            }
            let mut iterations = 0usize;
            while iterations < 2000 {
                iterations += 1;
                let week_start = start_d + Duration::weeks(week_offset * interval);
                let monday_offset = week_start.weekday().num_days_from_monday() as i64;
                let week_monday = week_start - Duration::days(monday_offset);

                let mut any_before_limit = false;
                for wd in &target_days {
                    let cand = week_monday + Duration::days(wd.num_days_from_monday() as i64);
                    if cand < start_d || cand > max_limit {
                        continue;
                    }
                    any_before_limit = true;
                    if let Some(c) = count {
                        if emitted_total >= c {
                            return results;
                        }
                    }
                    emitted_total += 1;
                    let end_d = cand + Duration::days(span_days);
                    if end_d >= win_start_date && cand <= win_end_date {
                        results.push((cand, end_d));
                    }
                }
                if !any_before_limit && week_monday > max_limit {
                    break;
                }
                week_offset += 1;
            }
        }
        "MONTHLY" => {
            let mut step = 0i64;
            if count.is_none() && start_d + Duration::days(span_days) < win_start_date {
                let target_start = win_start_date - Duration::days(span_days);
                let month_diff = (target_start.year() - start_d.year()) as i64 * 12
                    + (target_start.month0() as i64 - start_d.month0() as i64);
                if month_diff > 0 {
                    step = (month_diff / interval - 1).max(0);
                }
            }
            let mut iterations = 0usize;
            while iterations < 1200 {
                iterations += 1;
                let total_months =
                    (start_d.year() * 12 + (start_d.month0() as i32)) + (step * interval) as i32;
                let year = total_months.div_euclid(12);
                let month = (total_months.rem_euclid(12) + 1) as u32;
                if let Some(cand) = NaiveDate::from_ymd_opt(year, month, start_d.day()) {
                    if cand > max_limit {
                        break;
                    }
                    if let Some(c) = count {
                        if emitted_total >= c {
                            break;
                        }
                    }
                    emitted_total += 1;
                    let end_d = cand + Duration::days(span_days);
                    if end_d >= win_start_date && cand <= win_end_date {
                        results.push((cand, end_d));
                    }
                }
                step += 1;
            }
        }
        "YEARLY" => {
            let mut step = 0i64;
            if count.is_none() && start_d + Duration::days(span_days) < win_start_date {
                let target_start = win_start_date - Duration::days(span_days);
                let year_diff = (target_start.year() - start_d.year()) as i64;
                if year_diff > 0 {
                    step = (year_diff / interval - 1).max(0);
                }
            }
            let mut iterations = 0usize;
            while iterations < 400 {
                iterations += 1;
                let year = start_d.year() + (step * interval) as i32;
                if let Some(cand) = NaiveDate::from_ymd_opt(year, start_d.month(), start_d.day()) {
                    if cand > max_limit {
                        break;
                    }
                    if let Some(c) = count {
                        if emitted_total >= c {
                            break;
                        }
                    }
                    emitted_total += 1;
                    let end_d = cand + Duration::days(span_days);
                    if end_d >= win_start_date && cand <= win_end_date {
                        results.push((cand, end_d));
                    }
                }
                step += 1;
            }
        }
        _ => {
            let end_d = start_d + Duration::days(span_days);
            if end_d >= win_start_date && start_d <= win_end_date {
                results.push((start_d, end_d));
            }
        }
    }

    results
}

fn is_excluded_timed(occ_start: i64, exdates: &[IcsTime]) -> bool {
    if exdates.is_empty() {
        return false;
    }
    let occ_utc_date = DateTime::from_timestamp(occ_start, 0).map(|d| d.date_naive());
    let occ_local_date = Local.timestamp_opt(occ_start, 0).single().map(|d| d.date_naive());
    exdates.iter().any(|ex| match ex {
        IcsTime::DateTimeUtc(ts) => (occ_start - *ts).abs() < 60,
        IcsTime::Date(d) => occ_local_date == Some(*d) || occ_utc_date == Some(*d),
    })
}

fn is_excluded_all_day(occ_start_d: NaiveDate, exdates: &[IcsTime]) -> bool {
    if exdates.is_empty() {
        return false;
    }
    exdates.iter().any(|ex| match ex {
        IcsTime::Date(d) => *d == occ_start_d,
        IcsTime::DateTimeUtc(ts) => {
            Local
                .timestamp_opt(*ts, 0)
                .single()
                .map(|dt| dt.date_naive() == occ_start_d)
                .unwrap_or(false)
                || DateTime::from_timestamp(*ts, 0)
                    .map(|dt| dt.date_naive() == occ_start_d)
                    .unwrap_or(false)
        }
    })
}

pub fn parse_ics_to_todos(ics_text: &str, window_start: i64, window_end: i64) -> Vec<ExternalTodo> {
    let mut events = Vec::new();
    let mut current: Option<RawEvent> = None;

    for line in unfold_lines(ics_text) {
        if line == "BEGIN:VEVENT" {
            current = Some(RawEvent::default());
            continue;
        }
        if line == "END:VEVENT" {
            if let Some(ev) = current.take() {
                events.push(ev);
            }
            continue;
        }
        let Some(ev) = current.as_mut() else {
            continue;
        };
        let Some((lhs, val)) = line.split_once(':') else {
            continue;
        };
        let (prop, params) = lhs.split_once(';').unwrap_or((lhs, ""));
        match prop.to_uppercase().as_str() {
            "UID" => ev.uid = Some(val.trim().to_string()),
            "SUMMARY" => ev.summary = Some(unescape_ics_text(val.trim())),
            "DESCRIPTION" => ev.description = Some(unescape_ics_text(val.trim())),
            "LOCATION" => ev.location = Some(unescape_ics_text(val.trim())),
            "URL" => ev.url = Some(val.trim().to_string()),
            "STATUS" => ev.status = Some(val.trim().to_uppercase()),
            "DTSTART" => ev.dtstart = parse_ics_time(params, val),
            "DTEND" => ev.dtend = parse_ics_time(params, val),
            "RRULE" => ev.rrule = Some(val.trim().to_string()),
            "EXDATE" => {
                for token in val.split(',') {
                    let trimmed = token.trim();
                    if !trimmed.is_empty() {
                        if let Some(ex) = parse_ics_time(params, trimmed) {
                            ev.exdates.push(ex);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let mut todos = Vec::new();
    let win_start_date = DateTime::from_timestamp(window_start, 0)
        .map(|d| d.date_naive())
        .unwrap_or_else(|| Utc::now().date_naive());
    let win_end_date = DateTime::from_timestamp(window_end, 0)
        .map(|d| d.date_naive())
        .unwrap_or_else(|| Utc::now().date_naive());

    for ev in events {
        if ev.status.as_deref() == Some("CANCELLED") {
            continue;
        }
        let Some(uid) = ev.uid.filter(|u| !u.is_empty()) else {
            continue;
        };
        let Some(title) = ev.summary.filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let notes = ev.description.unwrap_or_default();
        let (link, links) =
            collect_ics_links(ev.url.as_deref(), ev.location.as_deref(), &notes);

        match ev.dtstart {
            Some(IcsTime::Date(start_d)) => {
                // RFC 5545 DTEND for VALUE=DATE is exclusive -> subtract 1 day for inclusive end_date
                let end_d = match ev.dtend {
                    Some(IcsTime::Date(e)) if e > start_d => e - Duration::days(1),
                    _ => start_d,
                };
                let span_days = (end_d - start_d).num_days().max(0);
                if let Some(rrule) = ev.rrule {
                    for (occ_start_d, occ_end_d) in
                        expand_rrule_all_day(start_d, span_days, &rrule, win_start_date, win_end_date)
                    {
                        if is_excluded_all_day(occ_start_d, &ev.exdates) {
                            continue;
                        }
                        let start_str = occ_start_d.format("%Y-%m-%d").to_string();
                        todos.push(ExternalTodo {
                            external_id: format!("{uid}#{start_str}"),
                            title: title.clone(),
                            notes: notes.clone(),
                            match_body: String::new(),
                            link: link.clone(),
                            links: links.clone(),
                            kind: TodoKind::Task,
                            schedule: Schedule::AllDay {
                                start_date: start_str,
                                end_date: occ_end_d.format("%Y-%m-%d").to_string(),
                            },
                            important: None,
                            urgent: None,
                        });
                    }
                } else if end_d >= win_start_date
                    && start_d <= win_end_date
                    && !is_excluded_all_day(start_d, &ev.exdates)
                {
                    todos.push(ExternalTodo {
                        external_id: uid,
                        title,
                        notes,
                        match_body: String::new(),
                        link,
                        links,
                        kind: TodoKind::Task,
                        schedule: Schedule::AllDay {
                            start_date: start_d.format("%Y-%m-%d").to_string(),
                            end_date: end_d.format("%Y-%m-%d").to_string(),
                        },
                        important: None,
                        urgent: None,
                    });
                }
            }
            Some(IcsTime::DateTimeUtc(start_ts)) => {
                let end_ts = match ev.dtend {
                    Some(IcsTime::DateTimeUtc(e)) if e > start_ts => e,
                    _ => start_ts + 1800, // default 30 minutes
                };
                let duration = end_ts - start_ts;

                if let Some(rrule) = ev.rrule {
                    for (occ_start, occ_end) in
                        expand_rrule_timed(start_ts, duration, &rrule, window_start, window_end)
                    {
                        if is_excluded_timed(occ_start, &ev.exdates) {
                            continue;
                        }
                        let occ_iso = DateTime::from_timestamp(occ_start, 0)
                            .map(|d| d.to_rfc3339())
                            .unwrap_or_else(|| occ_start.to_string());
                        todos.push(ExternalTodo {
                            external_id: format!("{uid}#{occ_iso}"),
                            title: title.clone(),
                            notes: notes.clone(),
                            match_body: String::new(),
                            link: link.clone(),
                            links: links.clone(),
                            kind: TodoKind::Meeting,
                            schedule: Schedule::Timed {
                                start_at: occ_start,
                                end_at: Some(occ_end),
                            },
                            important: None,
                            urgent: None,
                        });
                    }
                } else if end_ts >= window_start
                    && start_ts <= window_end
                    && !is_excluded_timed(start_ts, &ev.exdates)
                {
                    todos.push(ExternalTodo {
                        external_id: uid,
                        title,
                        notes,
                        match_body: String::new(),
                        link,
                        links,
                        kind: TodoKind::Meeting,
                        schedule: Schedule::Timed {
                            start_at: start_ts,
                            end_at: Some(end_ts),
                        },
                        important: None,
                        urgent: None,
                    });
                }
            }
            None => {}
        }
    }

    todos
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_outlook_ics_timed_all_day_cancelled_and_weekly_rrule() {
        let sample = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:standup-1\r\n\
SUMMARY:Weekly Standup\r\n\
DTSTART:20261207T020000Z\r\n\
DTEND:20261207T023000Z\r\n\
RRULE:FREQ=WEEKLY;COUNT=3\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:allday-1\r\n\
SUMMARY:Company Offsite\r\n\
DTSTART;VALUE=DATE:20261215\r\n\
DTEND;VALUE=DATE:20261217\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:cancelled-1\r\n\
SUMMARY:Cancelled Sync\r\n\
STATUS:CANCELLED\r\n\
DTSTART:20261212T080000Z\r\n\
DTEND:20261212T090000Z\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let win_start = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap().timestamp();
        let win_end = Utc.with_ymd_and_hms(2026, 12, 31, 0, 0, 0).unwrap().timestamp();
        let items = parse_ics_to_todos(sample, win_start, win_end);

        // 3 weekly standups + 1 all-day event; cancelled event skipped
        assert_eq!(items.len(), 4);
        assert_eq!(
            items.iter().filter(|i| i.kind == TodoKind::Meeting).count(),
            3
        );
        let allday = items.iter().find(|i| i.external_id == "allday-1").unwrap();
        assert_eq!(
            allday.schedule,
            Schedule::AllDay {
                start_date: "2026-12-15".into(),
                end_date: "2026-12-16".into(), // exclusive 17 -> inclusive 16
            }
        );
    }

    #[test]
    fn expands_long_running_weekly_and_monthly_rrule_without_truncation() {
        let sample = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:old-weekly\r\n\
SUMMARY:Legacy Weekly\r\n\
DTSTART:20100104T090000Z\r\n\
DTEND:20100104T100000Z\r\n\
RRULE:FREQ=WEEKLY;BYDAY=MO\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:old-monthly\r\n\
SUMMARY:Legacy Monthly\r\n\
DTSTART:20000115T080000Z\r\n\
DTEND:20000115T090000Z\r\n\
RRULE:FREQ=MONTHLY\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let win_start = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap().timestamp();
        let win_end = Utc.with_ymd_and_hms(2026, 12, 31, 23, 59, 59).unwrap().timestamp();
        let items = parse_ics_to_todos(sample, win_start, win_end);

        let weekly_count = items.iter().filter(|i| i.title == "Legacy Weekly").count();
        let monthly_count = items.iter().filter(|i| i.title == "Legacy Monthly").count();
        // December 2026 has 4 Mondays (7, 14, 21, 28) and 1 occurrence on the 15th
        assert_eq!(weekly_count, 4);
        assert_eq!(monthly_count, 1);
    }

    #[test]
    fn supports_exdate_and_yearly_recurrence_for_timed_and_all_day() {
        let sample = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:weekly-ex\r\n\
SUMMARY:Weekly Sync\r\n\
DTSTART:20261207T020000Z\r\n\
DTEND:20261207T023000Z\r\n\
RRULE:FREQ=WEEKLY;COUNT=4\r\n\
EXDATE:20261214T020000Z,20261228T020000Z\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:yearly-bday\r\n\
SUMMARY:Team Anniversary\r\n\
DTSTART;VALUE=DATE:20151225\r\n\
DTEND;VALUE=DATE:20151226\r\n\
RRULE:FREQ=YEARLY\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:yearly-timed\r\n\
SUMMARY:Annual Review\r\n\
DTSTART:20201220T090000Z\r\n\
DTEND:20201220T100000Z\r\n\
RRULE:FREQ=YEARLY\r\n\
EXDATE:20261220T090000Z\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let win_start = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap().timestamp();
        let win_end = Utc.with_ymd_and_hms(2026, 12, 31, 23, 59, 59).unwrap().timestamp();
        let items = parse_ics_to_todos(sample, win_start, win_end);

        // Weekly Sync: 4 occurrences minus 2 EXDATEs = 2
        assert_eq!(items.iter().filter(|i| i.title == "Weekly Sync").count(), 2);
        // Yearly all-day anniversary appears on 2026-12-25
        let bday = items.iter().find(|i| i.title == "Team Anniversary").unwrap();
        assert_eq!(
            bday.schedule,
            Schedule::AllDay {
                start_date: "2026-12-25".into(),
                end_date: "2026-12-25".into(),
            }
        );
        // Yearly timed review on 2026-12-20 is excluded by EXDATE
        assert!(items.iter().all(|i| i.title != "Annual Review"));
    }
}
