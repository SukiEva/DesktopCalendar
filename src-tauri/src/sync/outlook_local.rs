use async_trait::async_trait;
#[cfg(any(target_os = "windows", test))]
use chrono::{Duration, Local, NaiveDate, NaiveDateTime, TimeZone};
use serde::{Deserialize, Serialize};

#[cfg(any(target_os = "windows", test))]
use crate::domain::{Schedule, TodoKind, TodoLink};
#[cfg(any(target_os = "windows", test))]
use crate::sync::ExternalTodo;
#[cfg(target_os = "windows")]
use crate::sync::SyncPayload;
use crate::sync::{FetchOutcome, SourceError, SyncContext, TodoSource};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BodyLinkRule {
    #[serde(default)]
    pub label: String,
    pub pattern: String,
    #[serde(default)]
    pub is_primary: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OutlookLocalConfig {
    #[serde(default = "default_poll_minutes")]
    pub poll_interval_minutes: u32,
    #[serde(default = "default_past_days")]
    pub window_past_days: i64,
    #[serde(default = "default_future_days")]
    pub window_future_days: i64,
    #[serde(default = "default_true")]
    pub exclude_declined: bool,
    #[serde(default)]
    pub default_important: bool,
    #[serde(default)]
    pub default_urgent: bool,
    #[serde(default)]
    pub body_link_regex: String,
    #[serde(default)]
    pub body_link_rules: Vec<BodyLinkRule>,
}

pub fn compile_body_link_regex(pattern: &str) -> Result<Option<regex::Regex>, String> {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    regex::Regex::new(trimmed)
        .map(Some)
        .map_err(|e| format!("Invalid body_link_regex: {e}"))
}

pub fn compile_body_link_rules(
    rules: &[BodyLinkRule],
    legacy_regex: &str,
) -> Result<Vec<(String, regex::Regex, bool)>, String> {
    let mut compiled = Vec::new();
    for rule in rules {
        let pat = rule.pattern.trim();
        if pat.is_empty() {
            continue;
        }
        let re = regex::Regex::new(pat)
            .map_err(|e| format!("Invalid body_link_rules pattern '{}': {e}", pat))?;
        compiled.push((rule.label.trim().to_string(), re, rule.is_primary));
    }
    if compiled.is_empty() {
        if let Some(re) = compile_body_link_regex(legacy_regex)? {
            compiled.push((String::new(), re, false));
        }
    }
    Ok(compiled)
}

#[cfg(target_os = "windows")]
const MAX_WINDOW_DAYS: i64 = 3650;

fn default_poll_minutes() -> u32 {
    10
}
fn default_past_days() -> i64 {
    7
}
fn default_future_days() -> i64 {
    90
}
fn default_true() -> bool {
    true
}

pub struct OutlookLocalSource {
    pub config: OutlookLocalConfig,
}

/// Returns true only on Windows when Classic Outlook (`Outlook.Application`) COM ProgID is registered.
/// On macOS and Linux, no Outlook COM code is compiled and this always returns false.
pub fn is_classic_outlook_available() -> bool {
    #[cfg(target_os = "windows")]
    {
        win_com::is_progid_registered()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[async_trait]
impl TodoSource for OutlookLocalSource {
    fn source_type(&self) -> &'static str {
        "outlook_local"
    }

    async fn fetch(&self, ctx: &SyncContext) -> Result<FetchOutcome, SourceError> {
        #[cfg(target_os = "windows")]
        {
            let compiled_rules = compile_body_link_rules(
                &self.config.body_link_rules,
                &self.config.body_link_regex,
            )
            .map_err(SourceError::Parse)?;
            let include_body = !compiled_rules.is_empty() || ctx.include_body;
            let window_start =
                ctx.now_utc - self.config.window_past_days.clamp(0, MAX_WINDOW_DAYS) * 86_400;
            let window_end =
                ctx.now_utc + self.config.window_future_days.clamp(1, MAX_WINDOW_DAYS) * 86_400;
            let exclude_declined = self.config.exclude_declined;
            let raw_items = tokio::task::spawn_blocking(move || {
                win_com::fetch_calendar_appointments(window_start, window_end, include_body)
            })
            .await
            .map_err(|e| SourceError::Parse(format!("Outlook COM task failed: {e}")))??;

            let todos: Vec<ExternalTodo> = raw_items
                .into_iter()
                .filter_map(|raw| {
                    map_appointment_to_external_todo_with_rules(
                        &raw,
                        exclude_declined,
                        &compiled_rules,
                    )
                })
                .collect();

            Ok(FetchOutcome {
                payload: Some(SyncPayload::FullSnapshot(todos)),
                next_etag: None,
            })
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = ctx;
            Err(SourceError::Parse(
                "Local Classic Outlook sync is only supported on Windows".into(),
            ))
        }
    }
}

#[cfg(any(target_os = "windows", test))]
#[derive(Debug, Clone)]
pub(crate) struct RawOutlookAppointment {
    pub entry_id: String,
    pub global_id: String,
    pub subject: String,
    pub location: String,
    pub body: String,
    pub start_ole: f64,
    pub end_ole: f64,
    pub all_day_event: bool,
    pub is_recurring: bool,
    /// Outlook OlMeetingStatus: 0 = NonMeeting, 1 = Meeting, 3 = Received, 5 = Canceled, 7 = ReceivedAndCanceled
    pub meeting_status: i32,
    /// Outlook OlResponseStatus: 0 = None, 1 = Organized, 2 = Tentative, 3 = Accepted, 4 = Declined, 5 = NotResponded
    pub response_status: i32,
}

/// Converts a Windows OLE Automation DATE (days since 1899-12-30 in local time)
/// into a `NaiveDateTime`.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn ole_date_to_naive(ole_days: f64) -> Option<NaiveDateTime> {
    if !ole_days.is_finite() || ole_days < 1.0 || ole_days > 200_000.0 {
        return None;
    }
    let epoch = NaiveDate::from_ymd_opt(1899, 12, 30)?.and_hms_opt(0, 0, 0)?;
    let whole_days = ole_days.trunc() as i64;
    let frac_secs = (ole_days.fract() * 86_400.0).round() as i64;
    Some(epoch + Duration::days(whole_days) + Duration::seconds(frac_secs))
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn ole_date_to_local_timestamp(ole_days: f64) -> Option<i64> {
    let naive = ole_date_to_naive(ole_days)?;
    let dt = Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&naive).latest())?;
    Some(dt.timestamp())
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn extract_meeting_link(location: &str) -> String {
    for token in location.split_whitespace() {
        let trimmed = token.trim_matches(|c: char| {
            matches!(c, '<' | '>' | '(' | ')' | '[' | ']' | ',' | ';' | '"' | '\'')
        });
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            return trimmed.to_string();
        }
    }
    String::new()
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn extract_links_from_body(
    body: &str,
    rules: &[(String, regex::Regex, bool)],
) -> Vec<TodoLink> {
    if body.is_empty() || rules.is_empty() {
        return Vec::new();
    }
    let mut results: Vec<TodoLink> = Vec::new();
    for (label, re, is_primary_rule) in rules {
        for caps in re.captures_iter(body) {
            let Some(m) = caps.get(1).or_else(|| caps.get(0)) else {
                continue;
            };
            let candidate = m.as_str().trim().trim_matches(|c: char| {
                matches!(
                    c,
                    '<' | '>'
                        | '('
                        | ')'
                        | '['
                        | ']'
                        | ','
                        | ';'
                        | '"'
                        | '\''
                        | '.'
                        | '。'
                        | '，'
                        | '；'
                        | '）'
                        | '（'
                        | '】'
                        | '【'
                        | '》'
                        | '《'
                )
            });
            if (candidate.starts_with("https://") && candidate.len() > "https://".len())
                || (candidate.starts_with("http://") && candidate.len() > "http://".len())
            {
                if let Some(existing) = results.iter_mut().find(|l| l.url == candidate) {
                    if existing.label.is_empty() && !label.is_empty() {
                        existing.label = label.clone();
                    }
                    if *is_primary_rule {
                        existing.is_primary = true;
                    }
                } else {
                    results.push(TodoLink {
                        label: label.clone(),
                        url: candidate.to_string(),
                        is_primary: *is_primary_rule,
                    });
                }
            }
        }
    }
    results
}

#[cfg(any(target_os = "windows", test))]
#[allow(dead_code)]
pub(crate) fn extract_link_from_body(body: &str, re: &regex::Regex) -> Option<String> {
    extract_links_from_body(body, &[(String::new(), re.clone(), false)])
        .into_iter()
        .next()
        .map(|l| l.url)
}

#[cfg(any(target_os = "windows", test))]
#[allow(dead_code)]
pub(crate) fn map_appointment_to_external_todo(
    raw: &RawOutlookAppointment,
    exclude_declined: bool,
    body_link_regex: Option<&regex::Regex>,
) -> Option<ExternalTodo> {
    let rules: Vec<(String, regex::Regex, bool)> = body_link_regex
        .map(|re| vec![(String::new(), re.clone(), false)])
        .unwrap_or_default();
    map_appointment_to_external_todo_with_rules(raw, exclude_declined, &rules)
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn map_appointment_to_external_todo_with_rules(
    raw: &RawOutlookAppointment,
    exclude_declined: bool,
    body_link_rules: &[(String, regex::Regex, bool)],
) -> Option<ExternalTodo> {
    let title = raw.subject.trim();
    if title.is_empty() {
        return None;
    }

    // Filter out canceled meetings (olMeetingCanceled = 5, olMeetingReceivedAndCanceled = 7)
    if matches!(raw.meeting_status, 5 | 7) {
        return None;
    }
    // Filter out declined meetings (olResponseDeclined = 4)
    if exclude_declined && raw.response_status == 4 {
        return None;
    }

    let start_naive = ole_date_to_naive(raw.start_ole)?;
    let end_naive = ole_date_to_naive(raw.end_ole).unwrap_or(start_naive);

    let mut links = extract_links_from_body(&raw.body, body_link_rules);
    let loc_link = extract_meeting_link(&raw.location);
    if !loc_link.is_empty() && !links.iter().any(|l| l.url == loc_link) {
        links.push(TodoLink {
            label: String::new(),
            url: loc_link,
            is_primary: false,
        });
    }
    let primary_idx = links.iter().position(|l| l.is_primary).unwrap_or(0);
    for (idx, item) in links.iter_mut().enumerate() {
        item.is_primary = idx == primary_idx;
    }
    let link = links
        .get(primary_idx)
        .map(|l| l.url.clone())
        .unwrap_or_default();
    let notes = raw.location.trim().to_string();

    let (kind, schedule, instance_suffix) = if raw.all_day_event {
        let start_d = start_naive.date();
        // Outlook stores all-day End as midnight of the following day; convert to inclusive end_date
        let end_d = if end_naive.date() > start_d
            && end_naive.time() == chrono::NaiveTime::from_hms_opt(0, 0, 0).unwrap()
        {
            end_naive.date() - Duration::days(1)
        } else if end_naive.date() >= start_d {
            end_naive.date()
        } else {
            start_d
        };
        (
            TodoKind::Task,
            Schedule::AllDay {
                start_date: start_d.format("%Y-%m-%d").to_string(),
                end_date: end_d.format("%Y-%m-%d").to_string(),
            },
            start_d.format("%Y%m%d").to_string(),
        )
    } else {
        let start_ts = ole_date_to_local_timestamp(raw.start_ole)?;
        let raw_end_ts = ole_date_to_local_timestamp(raw.end_ole).unwrap_or(start_ts + 1800);
        let end_ts = if raw_end_ts > start_ts {
            raw_end_ts
        } else {
            start_ts + 1800
        };
        let is_meeting = raw.meeting_status != 0 || !link.is_empty();
        (
            if is_meeting {
                TodoKind::Meeting
            } else {
                TodoKind::Task
            },
            Schedule::Timed {
                start_at: start_ts,
                end_at: Some(end_ts),
            },
            start_ts.to_string(),
        )
    };

    let base_id = if !raw.global_id.trim().is_empty() {
        raw.global_id.trim()
    } else if !raw.entry_id.trim().is_empty() {
        raw.entry_id.trim()
    } else {
        title
    };
    let external_id = if raw.is_recurring {
        format!("outlook:{}:{}", base_id, instance_suffix)
    } else {
        format!("outlook:{}", base_id)
    };

    Some(ExternalTodo {
        external_id,
        title: title.to_string(),
        notes,
        match_body: raw.body.clone(),
        link,
        links,
        kind,
        schedule,
        important: None,
        urgent: None,
    })
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn format_outlook_jet_datetime(ts: i64) -> Option<String> {
    let dt = Local.timestamp_opt(ts, 0).single()?;
    // Outlook Jet Restrict queries expect date-time literals without seconds.
    Some(dt.format("%Y-%m-%d %H:%M").to_string())
}

/// Builds an Outlook Jet filter string for `Items.Restrict(...)` with a 1-day
/// safety pad on both ends so all-day / DST boundary events are never clipped.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn build_outlook_restrict_filter(window_start: i64, window_end: i64) -> Option<String> {
    let padded_start = format_outlook_jet_datetime(window_start.saturating_sub(86_400))?;
    let padded_end = format_outlook_jet_datetime(window_end.saturating_add(86_400))?;
    Some(format!(
        "[Start] <= '{padded_end}' AND [End] >= '{padded_start}'"
    ))
}

#[cfg(target_os = "windows")]
mod win_com {
    use windows::core::{BSTR, GUID, Interface, PCWSTR, VARIANT};
    use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::System::Com::{
        CLSIDFromProgID, CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch,
        CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, DISPATCH_METHOD, DISPATCH_PROPERTYGET,
        DISPATCH_PROPERTYPUT, DISPPARAMS,
    };
    use windows::Win32::System::Ole::{GetActiveObject, DISPID_PROPERTYPUT};
    use windows::Win32::System::Variant::{VariantChangeType, VAR_CHANGE_FLAGS, VT_R8};

    use super::{
        build_outlook_restrict_filter, ole_date_to_local_timestamp, RawOutlookAppointment,
    };
    use crate::sync::SourceError;

    const OL_FOLDER_CALENDAR: i32 = 9;
    const MAX_SCAN_ITEMS: usize = 10_000;

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn is_progid_registered() -> bool {
        let wide = to_wide_null("Outlook.Application");
        unsafe { CLSIDFromProgID(PCWSTR(wide.as_ptr())).is_ok() }
    }

    struct ComGuard {
        should_uninit: bool,
    }

    impl ComGuard {
        fn init_sta() -> Result<Self, SourceError> {
            unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                if hr == S_OK || hr == S_FALSE {
                    Ok(Self {
                        should_uninit: true,
                    })
                } else if hr == RPC_E_CHANGED_MODE {
                    Ok(Self {
                        should_uninit: false,
                    })
                } else {
                    Err(SourceError::Parse(format!(
                        "COM initialization failed: {hr:?}"
                    )))
                }
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe { CoUninitialize() };
            }
        }
    }

    unsafe fn get_dispid(disp: &IDispatch, name: &str) -> Result<i32, SourceError> {
        let wide = to_wide_null(name);
        let name_ptr = PCWSTR(wide.as_ptr());
        let mut dispid = 0i32;
        disp.GetIDsOfNames(&GUID::zeroed(), &name_ptr, 1, 0, &mut dispid)
            .map_err(|e| SourceError::Parse(format!("Outlook COM GetIDsOfNames({name}): {e}")))?;
        Ok(dispid)
    }

    unsafe fn invoke_method(
        disp: &IDispatch,
        name: &str,
        mut args_in_call_order: Vec<VARIANT>,
    ) -> Result<VARIANT, SourceError> {
        let dispid = get_dispid(disp, name)?;
        // COM IDispatch expects arguments in reverse order
        args_in_call_order.reverse();
        let params = DISPPARAMS {
            rgvarg: if args_in_call_order.is_empty() {
                std::ptr::null_mut()
            } else {
                args_in_call_order.as_mut_ptr()
            },
            cArgs: args_in_call_order.len() as u32,
            rgdispidNamedArgs: std::ptr::null_mut(),
            cNamedArgs: 0,
        };
        let mut result = VARIANT::default();
        disp.Invoke(
            dispid,
            &GUID::zeroed(),
            0,
            DISPATCH_METHOD,
            &params,
            Some(&mut result),
            None,
            None,
        )
        .map_err(|e| SourceError::Parse(format!("Outlook COM call {name} failed: {e}")))?;
        Ok(result)
    }

    unsafe fn get_prop(disp: &IDispatch, name: &str) -> Result<VARIANT, SourceError> {
        let dispid = get_dispid(disp, name)?;
        let params = DISPPARAMS::default();
        let mut result = VARIANT::default();
        disp.Invoke(
            dispid,
            &GUID::zeroed(),
            0,
            DISPATCH_PROPERTYGET,
            &params,
            Some(&mut result),
            None,
            None,
        )
        .map_err(|e| SourceError::Parse(format!("Outlook COM get {name} failed: {e}")))?;
        Ok(result)
    }

    unsafe fn put_prop(disp: &IDispatch, name: &str, mut value: VARIANT) -> Result<(), SourceError> {
        let dispid = get_dispid(disp, name)?;
        let mut named = DISPID_PROPERTYPUT;
        let params = DISPPARAMS {
            rgvarg: &mut value,
            cArgs: 1,
            rgdispidNamedArgs: &mut named,
            cNamedArgs: 1,
        };
        disp.Invoke(
            dispid,
            &GUID::zeroed(),
            0,
            DISPATCH_PROPERTYPUT,
            &params,
            None,
            None,
            None,
        )
        .map_err(|e| SourceError::Parse(format!("Outlook COM set {name} failed: {e}")))?;
        Ok(())
    }

    unsafe fn variant_as_dispatch(v: &VARIANT) -> Option<IDispatch> {
        IDispatch::try_from(v).ok()
    }

    unsafe fn variant_as_string(v: &VARIANT) -> String {
        BSTR::try_from(v).map(|b| b.to_string()).unwrap_or_default()
    }

    unsafe fn variant_as_date(v: &VARIANT) -> Option<f64> {
        if let Ok(val) = f64::try_from(v) {
            return Some(val);
        }
        let mut dst = VARIANT::default();
        if VariantChangeType(&mut dst, v, VAR_CHANGE_FLAGS(0), VT_R8).is_ok() {
            f64::try_from(&dst).ok()
        } else {
            None
        }
    }

    unsafe fn variant_as_bool(v: &VARIANT) -> bool {
        bool::try_from(v).unwrap_or(false)
    }

    unsafe fn variant_as_i32(v: &VARIANT) -> i32 {
        i32::try_from(v).unwrap_or(0)
    }

    unsafe fn connect_outlook() -> Result<IDispatch, SourceError> {
        let wide = to_wide_null("Outlook.Application");
        let clsid = CLSIDFromProgID(PCWSTR(wide.as_ptr())).map_err(|_| {
            SourceError::Parse(
                "Classic Outlook is not installed or COM ProgID is unavailable".into(),
            )
        })?;

        // Prefer attaching to an already-running Classic Outlook instance
        let mut active_unk = None;
        if GetActiveObject(&clsid, None, &mut active_unk).is_ok() {
            if let Some(unk) = active_unk {
                if let Ok(disp) = unk.cast::<IDispatch>() {
                    return Ok(disp);
                }
            }
        }

        // Fall back to launching Classic Outlook COM server
        CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER).map_err(|e| {
            SourceError::Parse(format!(
                "Failed to connect to Classic Outlook (ensure Classic Outlook is configured): {e}"
            ))
        })
    }

    pub fn fetch_calendar_appointments(
        window_start: i64,
        window_end: i64,
        include_body: bool,
    ) -> Result<Vec<RawOutlookAppointment>, SourceError> {
        let _guard = ComGuard::init_sta()?;

        unsafe {
            let app = connect_outlook()?;
            let ns_var = invoke_method(&app, "GetNamespace", vec![VARIANT::from(BSTR::from("MAPI"))])?;
            let ns = variant_as_dispatch(&ns_var)
                .ok_or_else(|| SourceError::Parse("Outlook MAPI namespace unavailable".into()))?;

            let folder_var = invoke_method(
                &ns,
                "GetDefaultFolder",
                vec![VARIANT::from(OL_FOLDER_CALENDAR)],
            )?;
            let folder = variant_as_dispatch(&folder_var)
                .ok_or_else(|| SourceError::Parse("Outlook Calendar folder unavailable".into()))?;

            let items_var = get_prop(&folder, "Items")?;
            let items = variant_as_dispatch(&items_var)
                .ok_or_else(|| SourceError::Parse("Outlook Calendar Items unavailable".into()))?;

            // Sort ascending by [Start] before enabling IncludeRecurrences (required by Outlook OM)
            let _ = invoke_method(
                &items,
                "Sort",
                vec![
                    VARIANT::from(BSTR::from("[Start]")),
                    VARIANT::from(false),
                ],
            );
            let _ = put_prop(&items, "IncludeRecurrences", VARIANT::from(true));

            // Narrow the COM collection to the target time window before iterating so old
            // historical appointments do not exhaust MAX_SCAN_ITEMS. Fall back to the full
            // collection if Restrict fails on a particular Outlook/locale configuration.
            let (scan_items, used_restrict) =
                match build_outlook_restrict_filter(window_start, window_end).and_then(|filter| {
                    invoke_method(&items, "Restrict", vec![VARIANT::from(BSTR::from(filter))])
                        .ok()
                        .and_then(|v| variant_as_dispatch(&v))
                }) {
                    Some(restricted) => (restricted, true),
                    None => (items, false),
                };

            let mut out = Vec::new();
            let mut scanned = 0usize;
            let mut cur_var = invoke_method(&scan_items, "GetFirst", vec![])?;

            while let Some(item) = variant_as_dispatch(&cur_var) {
                scanned += 1;
                if scanned > MAX_SCAN_ITEMS {
                    break;
                }

                let start_ole = get_prop(&item, "Start")
                    .ok()
                    .and_then(|v| variant_as_date(&v));
                let end_ole = get_prop(&item, "End")
                    .ok()
                    .and_then(|v| variant_as_date(&v));

                if let (Some(s_ole), Some(e_ole)) = (start_ole, end_ole) {
                    if let (Some(s_ts), Some(e_ts)) = (
                        ole_date_to_local_timestamp(s_ole),
                        ole_date_to_local_timestamp(e_ole),
                    ) {
                        // Only early-break when scanning the full sorted collection; Restrict()
                        // collections are not guaranteed to stay strictly sorted with recurrence
                        // exceptions, so skip out-of-window padded items instead of stopping early.
                        if s_ts > window_end {
                            if !used_restrict {
                                break;
                            }
                        } else if e_ts >= window_start {
                            let subject = get_prop(&item, "Subject")
                                .map(|v| variant_as_string(&v))
                                .unwrap_or_default();
                            let location = get_prop(&item, "Location")
                                .map(|v| variant_as_string(&v))
                                .unwrap_or_default();
                            let body = if include_body {
                                get_prop(&item, "Body")
                                    .map(|v| variant_as_string(&v))
                                    .unwrap_or_default()
                            } else {
                                String::new()
                            };
                            let entry_id = get_prop(&item, "EntryID")
                                .map(|v| variant_as_string(&v))
                                .unwrap_or_default();
                            let global_id = get_prop(&item, "GlobalAppointmentID")
                                .map(|v| variant_as_string(&v))
                                .unwrap_or_default();
                            let all_day_event = get_prop(&item, "AllDayEvent")
                                .map(|v| variant_as_bool(&v))
                                .unwrap_or(false);
                            let is_recurring = get_prop(&item, "IsRecurring")
                                .map(|v| variant_as_bool(&v))
                                .unwrap_or(false);
                            let meeting_status = get_prop(&item, "MeetingStatus")
                                .map(|v| variant_as_i32(&v))
                                .unwrap_or(0);
                            let response_status = get_prop(&item, "ResponseStatus")
                                .map(|v| variant_as_i32(&v))
                                .unwrap_or(0);

                            out.push(RawOutlookAppointment {
                                entry_id,
                                global_id,
                                subject,
                                location,
                                body,
                                start_ole: s_ole,
                                end_ole: e_ole,
                                all_day_event,
                                is_recurring,
                                meeting_status,
                                response_status,
                            });
                        }
                    }
                }

                cur_var = match invoke_method(&scan_items, "GetNext", vec![]) {
                    Ok(v) => v,
                    Err(_) => break,
                };
            }

            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn naive_to_ole(y: i32, m: u32, d: u32, h: u32, min: u32) -> f64 {
        let epoch = NaiveDate::from_ymd_opt(1899, 12, 30)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let target = NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, min, 0)
            .unwrap();
        let diff = target - epoch;
        diff.num_seconds() as f64 / 86_400.0
    }

    #[test]
    fn ole_date_conversion_and_all_day_mapping() {
        let start_ole = naive_to_ole(2026, 12, 20, 0, 0);
        let end_ole = naive_to_ole(2026, 12, 22, 0, 0);
        let raw = RawOutlookAppointment {
            entry_id: "E1".into(),
            global_id: "G1".into(),
            subject: "Offsite Retreat".into(),
            location: "Hangzhou".into(),
            body: String::new(),
            start_ole,
            end_ole,
            all_day_event: true,
            is_recurring: false,
            meeting_status: 0,
            response_status: 1,
        };
        let todo = map_appointment_to_external_todo(&raw, true, None).unwrap();
        assert_eq!(todo.external_id, "outlook:G1");
        assert_eq!(todo.kind, TodoKind::Task);
        assert_eq!(
            todo.schedule,
            Schedule::AllDay {
                start_date: "2026-12-20".into(),
                end_date: "2026-12-21".into(),
            }
        );
    }

    #[test]
    fn filters_declined_and_canceled_and_extracts_meeting_link() {
        let start_ole = naive_to_ole(2026, 12, 20, 14, 0);
        let end_ole = naive_to_ole(2026, 12, 20, 15, 0);

        let declined = RawOutlookAppointment {
            entry_id: "E2".into(),
            global_id: "G2".into(),
            subject: "Declined Sync".into(),
            location: "".into(),
            body: String::new(),
            start_ole,
            end_ole,
            all_day_event: false,
            is_recurring: false,
            meeting_status: 3,
            response_status: 4,
        };
        assert!(map_appointment_to_external_todo(&declined, true, None).is_none());

        let canceled = RawOutlookAppointment {
            entry_id: "E3".into(),
            global_id: "G3".into(),
            subject: "Canceled Sync".into(),
            location: "".into(),
            body: String::new(),
            start_ole,
            end_ole,
            all_day_event: false,
            is_recurring: false,
            meeting_status: 5,
            response_status: 3,
        };
        assert!(map_appointment_to_external_todo(&canceled, true, None).is_none());

        let recurring_meeting = RawOutlookAppointment {
            entry_id: "E4".into(),
            global_id: "G4".into(),
            subject: "Weekly Architecture Sync".into(),
            location: "Teams (https://teams.microsoft.com/l/meetup-join/abc)".into(),
            body: String::new(),
            start_ole,
            end_ole,
            all_day_event: false,
            is_recurring: true,
            meeting_status: 1,
            response_status: 3,
        };
        let todo = map_appointment_to_external_todo(&recurring_meeting, true, None).unwrap();
        assert_eq!(todo.kind, TodoKind::Meeting);
        assert_eq!(todo.link, "https://teams.microsoft.com/l/meetup-join/abc");
        assert!(todo.external_id.starts_with("outlook:G4:"));
    }

    #[test]
    fn extracts_link_from_body_via_regex_with_capture_group_and_fallback() {
        let start_ole = naive_to_ole(2026, 12, 20, 10, 0);
        let end_ole = naive_to_ole(2026, 12, 20, 11, 0);

        // 1) Direct URL regex overrides location link
        let direct_re = compile_body_link_regex(r"https://meeting\.tencent\.com/dm/\S+")
            .unwrap()
            .unwrap();
        let raw_direct = RawOutlookAppointment {
            entry_id: "E5".into(),
            global_id: "G5".into(),
            subject: "Product Review".into(),
            location: "Room A (https://fallback.example.com/room)".into(),
            body: "帮助文档: https://docs.example.com\n点击链接入会：<https://meeting.tencent.com/dm/AbCd1234>。"
                .into(),
            start_ole,
            end_ole,
            all_day_event: false,
            is_recurring: false,
            meeting_status: 1,
            response_status: 3,
        };
        let todo = map_appointment_to_external_todo(&raw_direct, true, Some(&direct_re)).unwrap();
        assert_eq!(todo.link, "https://meeting.tencent.com/dm/AbCd1234");
        assert_eq!(todo.kind, TodoKind::Meeting);

        // 2) Capture group 1 extraction
        let group_re = compile_body_link_regex(r"加入会议[：:]\s*(https?://\S+)")
            .unwrap()
            .unwrap();
        let raw_group = RawOutlookAppointment {
            entry_id: "E6".into(),
            global_id: "G6".into(),
            subject: "Design Sync".into(),
            location: "Online".into(),
            body: "隐私说明: https://example.com/privacy\n加入会议：https://vc.feishu.cn/j/99887766."
                .into(),
            start_ole,
            end_ole,
            all_day_event: false,
            is_recurring: false,
            meeting_status: 0,
            response_status: 1,
        };
        let todo = map_appointment_to_external_todo(&raw_group, true, Some(&group_re)).unwrap();
        assert_eq!(todo.link, "https://vc.feishu.cn/j/99887766");
        assert_eq!(todo.kind, TodoKind::Meeting);

        // 3) Non-http match is ignored and falls back to location link
        let non_http_re = compile_body_link_regex(r"会议号[：:]\s*(\d+)")
            .unwrap()
            .unwrap();
        let raw_fallback = RawOutlookAppointment {
            entry_id: "E7".into(),
            global_id: "G7".into(),
            subject: "Fallback Test".into(),
            location: "https://teams.microsoft.com/l/meetup-join/fallback".into(),
            body: "会议号：123456789".into(),
            start_ole,
            end_ole,
            all_day_event: false,
            is_recurring: false,
            meeting_status: 1,
            response_status: 3,
        };
        let todo =
            map_appointment_to_external_todo(&raw_fallback, true, Some(&non_http_re)).unwrap();
        assert_eq!(
            todo.link,
            "https://teams.microsoft.com/l/meetup-join/fallback"
        );

        // 4) Empty regex returns Ok(None); invalid regex returns Err
        assert!(compile_body_link_regex("   ").unwrap().is_none());
        assert!(compile_body_link_regex("[unclosed").is_err());
    }

    #[test]
    fn builds_padded_outlook_restrict_filter_and_defaults() {
        let cfg: OutlookLocalConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.window_past_days, 7);
        assert_eq!(cfg.window_future_days, 90);

        let start_dt = Local.with_ymd_and_hms(2026, 12, 10, 9, 30, 0).unwrap();
        let end_dt = Local.with_ymd_and_hms(2026, 12, 20, 18, 15, 0).unwrap();
        let filter = build_outlook_restrict_filter(start_dt.timestamp(), end_dt.timestamp())
            .expect("filter should format");
        // Includes 1-day padding on both ends and omits seconds per Outlook Jet syntax
        assert_eq!(
            filter,
            "[Start] <= '2026-12-21 18:15' AND [End] >= '2026-12-09 09:30'"
        );
    }

    #[test]
    fn extracts_multiple_labeled_links_from_body_rules_and_merges_location() {
        let start_ole = 46371.375;
        let end_ole = 46371.4166666667;
        let rules = compile_body_link_rules(
            &[
                BodyLinkRule {
                    label: "腾讯会议".into(),
                    pattern: r"https://meeting\.tencent\.com/dm/\S+".into(),
                    is_primary: false,
                },
                BodyLinkRule {
                    label: "飞书文档".into(),
                    pattern: r"https://docs\.example\.com/\S+".into(),
                    is_primary: true,
                },
            ],
            "",
        )
        .unwrap();

        let raw = RawOutlookAppointment {
            entry_id: "E8".into(),
            global_id: "G8".into(),
            subject: "Product Review".into(),
            location: "https://teams.microsoft.com/l/meetup-join/backup".into(),
            body: "主会场：https://meeting.tencent.com/dm/RoomA 备选：https://meeting.tencent.com/dm/RoomB\nPRD：https://docs.example.com/prd-1".into(),
            start_ole,
            end_ole,
            all_day_event: false,
            is_recurring: false,
            meeting_status: 1,
            response_status: 3,
        };

        let todo = map_appointment_to_external_todo_with_rules(&raw, true, &rules).unwrap();
        // Rule 2 is marked is_primary: true, so its extracted URL becomes todo.link
        assert_eq!(todo.link, "https://docs.example.com/prd-1");
        assert_eq!(todo.links.len(), 4);
        assert_eq!(todo.links[0].label, "腾讯会议");
        assert!(!todo.links[0].is_primary);
        assert_eq!(todo.links[1].url, "https://meeting.tencent.com/dm/RoomB");
        assert_eq!(todo.links[2].label, "飞书文档");
        assert_eq!(todo.links[2].url, "https://docs.example.com/prd-1");
        assert!(todo.links[2].is_primary);
        assert_eq!(
            todo.links[3].url,
            "https://teams.microsoft.com/l/meetup-join/backup"
        );
    }
}
