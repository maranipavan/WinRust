//! topbar: widgets: the built-in processor and memory ones (#205) and the mods'. The `widget` blocks of the mods run in rs-launcher (with the user's normal rights, never in this
//! elevated bar); their texts arrive in %LOCALAPPDATA%\WinRust\widgets.txt, one per line, rewritten only when one
//! changes. They sit as small pills between the tray icons and the system group. Not on a side bar: text does not fit.
use super::*;
use std::sync::Mutex;

static TEXTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static STAMP: Mutex<Option<std::time::SystemTime>> = Mutex::new(None);

fn file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|a| PathBuf::from(a).join(r"WinRust\widgets.txt"))
}

static OWN: Mutex<Vec<String>> = Mutex::new(Vec::new()); // the built-in ones, left of the mods'
static TIMES: Mutex<(u64, u64)> = Mutex::new((0, 0)); // (idle, total) processor time at the last look

/// Percent busy between two (idle, total) readings.
fn busy(was: (u64, u64), now: (u64, u64)) -> u64 {
    let (idle, total) = (now.0.saturating_sub(was.0), now.1.saturating_sub(was.1));
    if total == 0 { 0 } else { (total.saturating_sub(idle) * 100 + total / 2) / total }
}

type Counters = HashMap<u32, (u64, u64)>;
static NETWORK: Mutex<Option<(std::time::Instant, Counters)>> = Mutex::new(None);

fn rates(before: &Counters, after: &Counters, seconds: f64) -> (u64, u64) {
    if seconds <= 0.0 { return (0, 0); }
    let mut bytes = (0u64, 0u64);
    for (index, &(rx, tx)) in after {
        if let Some(&(a, b)) = before.get(index) {
            bytes.0 = bytes.0.saturating_add(rx.saturating_sub(a));
            bytes.1 = bytes.1.saturating_add(tx.saturating_sub(b));
        }
    }
    ((bytes.0 as f64 / seconds) as u64, (bytes.1 as f64 / seconds) as u64)
}

fn network() -> Option<(u64, u64)> {
    use windows_sys::Win32::NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp};
    let mut table = null_mut();
    let mut current = Counters::new();
    unsafe {
        if GetIfTable2(&mut table) != 0 || table.is_null() { return None; }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        for row in rows {
            if row.OperStatus == IfOperStatusUp && !matches!(row.Type, IF_TYPE_SOFTWARE_LOOPBACK | IF_TYPE_TUNNEL) {
                current.insert(row.InterfaceIndex, (row.InOctets, row.OutOctets));
            }
        }
        FreeMibTable(table.cast());
    }
    let now = std::time::Instant::now();
    let mut last = NETWORK.lock().unwrap();
    let speed = last.as_ref().map(|(t, prev)| rates(prev, &current, now.duration_since(*t).as_secs_f64()));
    *last = Some((now, current));
    speed
}

fn speed(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if v < 999.5 { return format!("{v:.0} {unit}/s"); }
        v /= 1000.0;
    }
    ">999 TB/s".to_owned()
}

fn own() -> Vec<String> {
    use windows_sys::Win32::System::{SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX}, Threading::GetSystemTimes};
    let mut v = Vec::new();
    if crate::opt(Opt::CpuWidget) != 0 {
        let mut t: [FILETIME; 3] = unsafe { zeroed() };
        let [idle, kernel, user] = &mut t;
        unsafe { GetSystemTimes(idle, kernel, user) };
        let n = |f: &FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let now = (n(&t[0]), n(&t[1]) + n(&t[2])); // kernel time includes the idle time
        let was = std::mem::replace(&mut *TIMES.lock().unwrap(), now);
        v.push(format!("CPU {}%", busy(was, now)));
    }
    if crate::opt(Opt::MemWidget) != 0 {
        let mut m: MEMORYSTATUSEX = unsafe { zeroed() };
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        unsafe { GlobalMemoryStatusEx(&mut m) };
        v.push(format!("RAM {}%", m.dwMemoryLoad));
    }
    if crate::opt(Opt::NetWidget) != 0 {
        let (rx, tx) = network().unwrap_or_default();
        v.push(format!("↓ {}  ↑ {}", speed(rx), speed(tx)));
    } else {
        *NETWORK.lock().unwrap() = None;
    }
    v
}

fn texts() -> Vec<String> {
    let mut v = OWN.lock().unwrap().clone();
    v.extend(TEXTS.lock().unwrap().iter().cloned());
    v
}

/// Once a second: true when a widget's text changed.
pub(crate) fn poll() -> bool {
    let new = own();
    let changed = std::mem::replace(&mut *OWN.lock().unwrap(), new.clone()) != new;
    poll_mods() | changed
}

/// Reads the file again when it changed; true when the texts did.
fn poll_mods() -> bool {
    let Some(f) = file() else { return false };
    let stamp = std::fs::metadata(&f).and_then(|m| m.modified()).ok();
    if *STAMP.lock().unwrap() == stamp {
        return false;
    }
    *STAMP.lock().unwrap() = stamp;
    let new = parse(&std::fs::read_to_string(&f).unwrap_or_default());
    let mut t = TEXTS.lock().unwrap();
    let changed = *t != new;
    *t = new;
    changed
}

/// At most 6 widgets of at most 40 characters: a mod must not push the tray off the bar.
fn parse(s: &str) -> Vec<String> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| l.chars().take(40).collect()).take(6).collect()
}

const PAD: i32 = 10; // inside a pill, each side
const GAP: i32 = 4;

// Measure and paint each pill using the same reserved width, even at 9 → 10 and 99 → 100.
fn width_sample(s: &str) -> &str {
    if s.starts_with("↓ ") && s.contains("  ↑ ") { return "↓ 888 MB/s  ↑ 888 MB/s"; }
    if let Some(pct) = s.strip_suffix('%') {
        if let Some((kind, n)) = pct.split_once(' ') {
            if n.parse::<u8>().is_ok_and(|n| n <= 100) {
                match kind { "CPU" => return "CPU 888%", "RAM" => return "RAM 888%", _ => {} }
            }
        }
    }
    s
}

/// The width the widgets take on the bar (0 without any, or on a side bar).
pub(crate) fn width() -> i32 {
    let t = texts();
    if t.is_empty() || vert() {
        return 0;
    }
    unsafe {
        let [_, f_small, _, _] = bar_fonts();
        let dc = CreateCompatibleDC(null_mut());
        let w: i32 = t.iter().map(|s| text_size(dc, f_small, width_sample(s)).0 + 2 * sc(PAD) + sc(GAP)).sum();
        DeleteDC(dc);
        w + sc(GAP)
    }
}

pub(crate) unsafe fn paint(dc: HDC, x0: i32, top: i32, bot: i32) {
    let t = texts();
    if t.is_empty() || vert() {
        return;
    }
    let [_, f_small, _, _] = bar_fonts();
    let mut x = x0 + sc(GAP);
    let (pt, pb) = (top + sc(4), bot - sc(4));
    for s in &t {
        let w = text_size(dc, f_small, width_sample(s)).0 + 2 * sc(PAD);
        fill(dc, RECT { left: x, top: pt, right: x + w, bottom: pb }, mix(pal().bg, pal().hover, 0.8), sc(8));
        SelectObject(dc, f_small);
        text(dc, s, RECT { left: x, top: pt, right: x + w, bottom: pb }, pal().text, DT_CENTER);
        x += w + sc(GAP);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn processor_load_is_the_share_not_idle() {
        assert_eq!(super::busy((100, 200), (150, 400)), 75);
        assert_eq!(super::busy((0, 0), (0, 0)), 0);
    }

    #[test]
    fn fixed_widget_widths_and_network_deltas() {
        use super::*;
        for n in [0, 9, 10, 99, 100] {
            assert_eq!(width_sample(&format!("CPU {n}%")), width_sample("CPU 100%"));
            assert_eq!(width_sample(&format!("RAM {n}%")), width_sample("RAM 100%"));
        }
        assert_eq!(width_sample("mod abc"), "mod abc");
        let before = Counters::from([(1, (110, 100)), (2, (20, 50))]);
        let after = Counters::from([(1, (510, 50)), (3, (9000, 8000))]);
        assert_eq!(rates(&before, &after, 2.0), (200, 0));
        assert_eq!(speed(1234000), "1 MB/s");
    }

    #[test]
    fn caps() {
        let many = (0..9).map(|i| format!("w{i}")).collect::<Vec<_>>().join("\n");
        assert_eq!(super::parse(&many).len(), 6);
        assert_eq!(super::parse(&"x".repeat(80))[0].chars().count(), 40);
        assert_eq!(super::parse("\n  \nCPU 5%\n"), vec!["CPU 5%"]);
    }
}
