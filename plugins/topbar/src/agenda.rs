//! Read-only iCalendar subscriptions. Windows Credential Manager stores the private feed URLs.
use chrono::{DateTime, Duration, Local, NaiveDate, Timelike};
use ical_rust::{DateOrDateTime, VCalendar};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
    time::{Duration as Timeout, Instant},
};
use windows_sys::Win32::Security::Credentials::*;

const MAX_FEED: usize = 2 * 1024 * 1024;
// ISO date, optional local start time, summary.
type Rows = Vec<(String, Option<String>, String)>;
#[derive(Default)]
struct Agenda {
    feeds: BTreeMap<String, Rows>,
    dates: std::collections::BTreeSet<String>,
    stale: bool,
    refreshing: bool,
    last_reminder_minute: Option<i64>,
    next: Option<Instant>,
}
static AGENDA: LazyLock<Mutex<Agenda>> = LazyLock::new(|| Mutex::new(Agenda::default()));

fn valid_url(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() <= 2400
        && !url
            .bytes()
            .any(|b| b <= 32 || matches!(b, b'"' | b'\\' | 127))
}

fn subscriptions() -> Option<BTreeMap<String, String>> {
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
    let mut count = 0;
    let mut ptr = std::ptr::null_mut();
    unsafe {
        if CredEnumerateW(
            super::wide("WinRust.Calendar.*").as_ptr(),
            0,
            &mut count,
            &mut ptr,
        ) == 0
        {
            return (GetLastError() == ERROR_NOT_FOUND).then(BTreeMap::new);
        }
        let mut feeds = BTreeMap::new();
        for &entry in std::slice::from_raw_parts(ptr, count as usize) {
            let cred = &*entry;
            if cred.Type != CRED_TYPE_GENERIC
                || cred.CredentialBlob.is_null()
                || cred.TargetName.is_null()
            {
                continue;
            }
            let data =
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
            let units: Vec<_> = data
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect();
            let url = String::from_utf16_lossy(&units)
                .trim_end_matches('\0')
                .to_owned();
            let name = windows::core::PCWSTR(cred.TargetName)
                .to_string()
                .unwrap_or_default();
            if let Some(label) = name.get("WinRust.Calendar.".len()..) {
                feeds.insert(label.to_owned(), url);
            }
        }
        CredFree(ptr.cast());
        Some(feeds)
    }
}

// The URL goes over a pipe. Neither a process listing nor a failed fetch prints it.
fn output(mut cmd: Command, input: Vec<u8>, limit: usize, seconds: u64) -> Option<Vec<u8>> {
    let mut child = cmd
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        stdout.take(limit as u64 + 1).read_to_end(&mut data).ok()?;
        (data.len() <= limit).then_some(data)
    });
    let deadline = Instant::now() + Timeout::from_secs(seconds);
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Timeout::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let wrote = writer.join().ok()?.is_ok();
    let data = reader.join().ok()??;
    (ok && wrote).then_some(data)
}

fn fetch(url: &str) -> Option<Rows> {
    if !valid_url(url) {
        return None;
    }
    let sys = PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\curl.exe");
    let mut curl = Command::new(sys);
    curl.args([
        "--disable",
        "--silent",
        "--fail",
        "--location",
        "--max-redirs",
        "3",
        "--globoff",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-time",
        "15",
        "--max-filesize",
        "2097152",
        "--config",
        "-",
    ]);
    let data = output(
        curl,
        format!("url = \"{url}\"\n").into_bytes(),
        MAX_FEED,
        20,
    )?;
    // A slow or malformed recurrence must not hold up or terminate the shell.
    let mut parser = Command::new(std::env::current_exe().ok()?);
    parser.arg("--calendar-read");
    serde_json::from_slice(&output(parser, data, MAX_FEED, 10)?).ok()
}

fn local_date(value: DateOrDateTime) -> NaiveDate {
    match value {
        DateOrDateTime::WholeDay(day) => day,
        DateOrDateTime::DateTime { utc, .. } => utc.with_timezone(&Local).date_naive(),
    }
}

fn expand(text: &str, today: NaiveDate) -> Option<Rows> {
    let calendar = VCalendar::try_from(text).ok()?;
    let first = today - Duration::days(31);
    let last = today + Duration::days(93);
    let mut rows = Vec::new();
    for mut event in calendar.events {
        if event
            .status
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("CANCELLED"))
        {
            continue;
        }
        let title: String = event
            .summary
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(180)
            .collect();
        // COUNT applies to generated occurrences before EXDATE and moved instances are removed.
        let exclusions = std::mem::take(&mut event.exdates);
        let overrides = std::mem::take(&mut event.overridden_dates);
        for range in event.iter() {
            let start = local_date(range.start);
            if start > last {
                break;
            }
            if exclusions.contains(&range.start) || overrides.contains(&range.start) {
                continue;
            }
            let mut end = local_date(range.end);
            let exclusive = match range.end {
                DateOrDateTime::WholeDay(_) => true,
                DateOrDateTime::DateTime { utc, .. } => {
                    utc.with_timezone(&Local).time() == chrono::NaiveTime::MIN
                }
            };
            if exclusive && end > start {
                end = end.pred_opt()?;
            }
            let mut day = start.max(first);
            while day <= end.max(start).min(last) {
                let time = match range.start {
                    DateOrDateTime::DateTime { utc, .. } if day == start => {
                        let local: DateTime<Local> = utc.into();
                        Some(format!("{:02}:{:02}", local.hour(), local.minute()))
                    }
                    _ => None,
                };
                rows.push((day.to_string(), time, title.clone()));
                if rows.len() > 4000 {
                    return None;
                }
                day = day.succ_opt()?;
            }
        }
    }
    rows.sort();
    Some(rows)
}

pub fn worker() -> bool {
    let mut text = String::new();
    if std::io::stdin()
        .take(MAX_FEED as u64 + 1)
        .read_to_string(&mut text)
        .is_err()
        || text.len() > MAX_FEED
    {
        return false;
    }
    expand(&text, Local::now().date_naive())
        .is_some_and(|rows| serde_json::to_writer(std::io::stdout(), &rows).is_ok())
}

pub fn refresh() {
    let mut a = AGENDA.lock().unwrap();
    if a.refreshing || a.next.is_some_and(|next| Instant::now() < next) {
        return;
    }
    a.refreshing = true;
    drop(a);
    std::thread::spawn(|| {
        let mut failed = false;
        if let Some(subs) = subscriptions() {
            AGENDA
                .lock()
                .unwrap()
                .feeds
                .retain(|k, _| subs.contains_key(k));
            for (name, url) in subs {
                if let Some(rows) = fetch(&url) {
                    AGENDA.lock().unwrap().feeds.insert(name, rows);
                } else {
                    failed = true;
                }
            }
        } else {
            failed = true;
        }
        let mut a = AGENDA.lock().unwrap();
        a.dates = a
            .feeds
            .values()
            .flatten()
            .map(|(day, _, _)| day.clone())
            .collect();
        a.refreshing = false;
        a.stale = failed;
        a.next = Some(
            Instant::now()
                + Timeout::from_secs(if failed || a.feeds.is_empty() {
                    60
                } else {
                    900
                }),
        );
    });
}

pub fn dates() -> std::collections::BTreeSet<String> {
    AGENDA.lock().unwrap().dates.clone()
}

pub fn events(day: &str) -> Vec<String> {
    let a = AGENDA.lock().unwrap();
    let mut entries = Vec::new();
    for (source, rows) in &a.feeds {
        for (_, time, label) in rows.iter().filter(|(d, _, _)| d == day) {
            entries.push(format!("{}  ·  {source}", event_label(time, label)));
        }
    }
    entries.sort();
    entries
}

fn event_label(time: &Option<String>, title: &str) -> String {
    match time {
        Some(time) => format!("{time}  {title}"),
        None => title.to_owned(),
    }
}

pub fn notify_due() {
    let mut agenda = AGENDA.lock().unwrap();
    if agenda.feeds.is_empty() {
        return;
    }
    let now = Local::now();
    let minute = now.timestamp().div_euclid(60);
    if agenda.last_reminder_minute.replace(minute) == Some(minute) {
        return;
    }
    let today = now.date_naive().to_string();
    let clock = now.format("%H:%M").to_string();
    let mut due = Vec::new();
    for (name, rows) in &agenda.feeds {
        for (day, start, title) in rows {
            if day == &today && start.as_deref() == Some(&clock) {
                due.push(super::notif::Note {
                    id: 0,
                    app: name.clone(),
                    text: title.clone(),
                });
            }
        }
    }
    drop(agenda);
    if due.is_empty() {
        return;
    }
    unsafe {
        use windows_sys::Win32::UI::Shell::{
            QUNS_ACCEPTS_NOTIFICATIONS, SHQueryUserNotificationState,
        };
        let mut state = 0;
        if SHQueryUserNotificationState(&mut state) < 0 || state != QUNS_ACCEPTS_NOTIFICATIONS {
            return;
        }
        super::notif::FRESH
            .lock()
            .unwrap()
            .extend(due.into_iter().take(super::notif::ROWS));
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
            super::BAR.load(std::sync::atomic::Ordering::Relaxed) as _,
            super::TOAST,
            0,
            0,
        );
    }
}

pub fn upcoming() -> Option<String> {
    let now = Local::now();
    let today = now.date_naive().to_string();
    let time = now.format("%H:%M").to_string();
    let a = AGENDA.lock().unwrap();
    if a.stale {
        return Some(winrust_common::t!("Не удалось обновить календарь", "Calendar refresh failed", ja: "カレンダーを更新できません", pt: "Falha ao atualizar o calendário", zh: "日历刷新失败").into());
    }
    a.feeds
        .values()
        .flatten()
        .filter(|(day, start, _)| {
            day > &today || (day == &today && start.as_ref().is_none_or(|t| t >= &time))
        })
        .min()
        .map(|(day, start, label)| format!("{day}   {}", event_label(start, label)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recurrence_exceptions_and_exclusive_all_day_end() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:one\r\nDTSTART;VALUE=DATE:20261210\r\nDTEND;VALUE=DATE:20261212\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\nEXDATE;VALUE=DATE:20261217\r\nSUMMARY:Team meeting\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let rows = expand(ics, NaiveDate::from_ymd_opt(2026, 12, 10).unwrap()).unwrap();
        assert_eq!(
            rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
            ["2026-12-10", "2026-12-11", "2026-12-24", "2026-12-25"]
        );
    }

    #[test]
    fn only_one_https_url_can_be_passed_to_curl() {
        assert!(valid_url("https://example.org/private.ics?key=secret"));
        assert!(!valid_url("file:///private.ics"));
        assert!(!valid_url("https://example.org/\"\nurl=other"));
    }
}
