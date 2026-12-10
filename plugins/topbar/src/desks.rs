//! Task View queries the Windows virtual-desktop broker in a time-limited child.
//! Its private COM interfaces vary by OS build. A missing broker leaves the window grid usable.
use super::*;
use std::mem::size_of_val;
use windows::Win32::System::Com::CoUninitialize;
use windows_sys::Win32::UI::Controls::*;
use std::{io::Read, os::windows::process::CommandExt, process::{Command, Stdio}, time::{Duration, Instant}};

const READY: u32 = WM_APP + 46;
pub const STEP: u32 = WM_APP + 47;
pub static SHORTCUT_SUPPORTED: AtomicBool = AtomicBool::new(false);
pub fn check_shortcut_support() { SHORTCUT_SUPPORTED.store(compatible(), Relaxed); }
static STEPPING: AtomicBool = AtomicBool::new(false);

fn neighbor(current: usize, count: usize, next: bool) -> Option<usize> {
    if current >= count { return None; }
    if next { (current + 1 < count).then_some(current + 1) } else { current.checked_sub(1) }
}

pub fn step(next: bool) {
    if STEPPING.swap(true, Relaxed) { return; }
    std::thread::spawn(move || {
        let _ = invoke(vec![if next { "next" } else { "previous" }.into()]);
        STEPPING.store(false, Relaxed);
    });
}
type Snapshot = (String, Vec<(String, String)>); // current ID, then IDs and names in shell order
type Reply = (usize, bool, Option<Snapshot>);
static REPLIES: Mutex<Vec<Reply>> = Mutex::new(Vec::new());
thread_local! {
    static GENERATION: Cell<usize> = const { Cell::new(0) };
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static TABS: Cell<HWND> = const { Cell::new(null_mut()) };
    static LABEL: Cell<HWND> = const { Cell::new(null_mut()) };
    static IDS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static DRAG: Cell<Option<(HWND, u32, i32, i32)>> = const { Cell::new(None) };
}

fn supported(build: u32, revision: u32) -> bool {
    (build == 26100 && revision >= 2605) || build == 26200
}

fn compatible() -> bool {
    use windows_sys::Win32::System::Registry::*;
    let key = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let mut build = [0u16; 32];
    let mut revision = 0u32;
    let mut n = size_of_val(&build) as u32;
    unsafe {
        if RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), wide("CurrentBuildNumber").as_ptr(), RRF_RT_REG_SZ, null_mut(), build.as_mut_ptr().cast(), &mut n) != 0 { return false; }
        n = 4;
        if RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), wide("UBR").as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut revision as *mut u32).cast(), &mut n) != 0 { return false; }
    }
    let end = build.iter().position(|&x| x == 0).unwrap_or(build.len());
    String::from_utf16_lossy(&build[..end]).parse().is_ok_and(|b| supported(b, revision))
}

fn snapshot() -> Option<Snapshot> {
    let current = winvd::get_current_desktop().ok()?.get_id().ok()?.to_u128().to_string();
    let mut rows = Vec::new();
    for (i, d) in winvd::get_desktops().ok()?.into_iter().enumerate() {
        let id = d.get_id().ok()?.to_u128().to_string();
        let name = d.get_name().ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("Desktop {}", i + 1));
        rows.push((id, name));
    }
    rows.iter().any(|(id, _)| *id == current).then_some((current, rows))
}

pub fn worker(args: &[String]) -> Option<()> {
    if !compatible() { return None; }
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?; }
    let result = worker_action(args);
    unsafe { CoUninitialize(); }
    result
}

fn worker_action(args: &[String]) -> Option<()> {
    if args.len() == 1 && args[0] == "list" {
        println!("{}", serde_json::to_string(&snapshot()?).ok()?);
        return Some(());
    }
    if let [direction] = args {
        if !matches!(direction.as_str(), "next" | "previous") { return None; }
        let desks = winvd::get_desktops().ok()?;
        let current = winvd::get_current_desktop().ok()?.get_id().ok()?;
        let index = desks.iter().position(|d| d.get_id().ok() == Some(current))?;
        if let Some(i) = neighbor(index, desks.len(), direction == "next") {
            winvd::switch_desktop(desks[i]).ok()?;
        }
        return Some(());
    }
    let id = windows_vd::core::GUID::from_u128(args.get(1)?.parse().ok()?);
    // Resolve the stable ID again: a desktop may have been deleted or reordered after opening the grid.
    let target = winvd::get_desktops().ok()?.into_iter().find(|d| d.get_id().ok() == Some(id))?;
    match args {
        [action, _] if action == "switch" => winvd::switch_desktop(target).ok(),
        [action, _, raw, owner] if action == "move" => {
            let hwnd = raw.parse::<usize>().ok()? as HWND;
            let pid: u32 = owner.parse().ok()?;
            let mut actual = 0;
            unsafe {
                if hwnd.is_null() || GetAncestor(hwnd, GA_ROOT) != hwnd || IsWindowVisible(hwnd) == 0 { return None; }
                GetWindowThreadProcessId(hwnd, &mut actual);
            }
            if pid == 0 || pid != actual { return None; }
            winvd::move_window_to_desktop(target, &windows_vd::Win32::Foundation::HWND(hwnd.cast())).ok()
        }
        _ => None,
    }
}

fn invoke(args: Vec<String>) -> Option<Vec<u8>> {
    let mut child = Command::new(std::env::current_exe().ok()?).arg("--desktop-worker").args(args)
        .creation_flags(0x08000000).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let pipe = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.take(1024 * 1024).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    });
    let started = Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) if started.elapsed() < Duration::from_secs(4) => std::thread::sleep(Duration::from_millis(25)),
            _ => { let _ = child.kill(); let _ = child.wait(); break false; }
        }
    };
    let bytes = reader.join().ok()??;
    ok.then_some(bytes)
}

fn request(args: Vec<String>, action: bool) {
    let generation = GENERATION.get();
    let sw = SWWND.get() as usize;
    std::thread::spawn(move || {
        let answer = invoke(args).and_then(|bytes| if action { Some((String::new(), vec![])) } else { serde_json::from_slice(&bytes).ok() });
        REPLIES.lock().unwrap().push((generation, action, answer));
        unsafe { PostMessageW(sw as HWND, READY, 0, 0); }
    });
}

pub fn begin() {
    ACTIVE.set(true);
    GENERATION.set(GENERATION.get().wrapping_add(1));
    request(vec!["list".into()], false);
}
pub fn active() -> bool { ACTIVE.get() }

pub unsafe fn clear() {
    ACTIVE.set(false);
    BUSY.set(false);
    if DRAG.take().is_some() && GetCapture() == SWWND.get() { ReleaseCapture(); }
    for h in [TABS.replace(null_mut()), LABEL.replace(null_mut())] {
        if !h.is_null() { DestroyWindow(h); }
    }
    IDS.with_borrow_mut(Vec::clear);
}

pub unsafe fn place(sw: HWND, width: i32, height: i32) {
    if !active() { return; }
    let mut item = TABS.get();
    if item.is_null() {
        item = LABEL.get();
        if item.is_null() {
            item = CreateWindowExW(0, wide("STATIC").as_ptr(), wide("Checking virtual desktops…").as_ptr(),
                WS_CHILD | WS_VISIBLE, 0, 0, 0, 0, sw, null_mut(), GetModuleHandleW(null()), null());
            LABEL.set(item);
        }
    }
    MoveWindow(item, sc(10), height - sc(37), width - sc(20), sc(30), 1);
}

unsafe fn loaded(sw: HWND, data: Option<Snapshot>) {
    let Some((current, rows)) = data else {
        SetWindowTextW(LABEL.get(), wide("Windows virtual desktops unavailable").as_ptr());
        return;
    };
    let common = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_TAB_CLASSES };
    InitCommonControlsEx(&common);
    let tabs = CreateWindowExW(0, wide("SysTabControl32").as_ptr(), null(), WS_CHILD | WS_VISIBLE | TCS_BUTTONS,
        0,0,0,0,sw,null_mut(),GetModuleHandleW(null()),null());
    if tabs.is_null() { return; }
    let mut ids = Vec::new();
    let mut selected = None;
    for (id, name) in rows {
        let mut title = wide(&name);
        let item = TCITEMW { mask: TCIF_TEXT, pszText: title.as_mut_ptr(), ..zeroed() };
        let i = ids.len();
        if SendMessageW(tabs, TCM_INSERTITEMW, i, &item as *const _ as isize) < 0 { continue; }
        if id == current { selected = Some(i); }
        ids.push(id);
    }
    SendMessageW(tabs, TCM_SETCURSEL, selected.unwrap_or(usize::MAX), 0);
    IDS.set(ids);
    TABS.set(tabs);
    let label = LABEL.replace(null_mut());
    if !label.is_null() { DestroyWindow(label); }
    let mut r: RECT = zeroed();
    GetClientRect(sw, &mut r);
    place(sw, r.right, r.bottom);
}

pub unsafe fn handle(sw: HWND, msg: u32, l: LPARAM) -> bool {
    if msg == READY {
        let replies = std::mem::take(&mut *REPLIES.lock().unwrap());
        for (generation, action, answer) in replies {
            if !active() || generation != GENERATION.get() { continue; }
            if action {
                SWITCHING.store(false, Relaxed);
                alt_done(true);
                if answer.is_none() {
                    MessageBoxW(BAR.load(Relaxed) as HWND, wide("Windows could not complete the virtual desktop action.").as_ptr(), wide("Task View").as_ptr(), MB_OK | MB_ICONINFORMATION);
                }
            } else { loaded(sw, answer); }
        }
        return true;
    }
    if msg == WM_NOTIFY && l != 0 && !TABS.get().is_null() {
        let hdr = &*(l as *const NMHDR);
        if hdr.hwndFrom == TABS.get() && hdr.code == TCN_SELCHANGE {
            let index = SendMessageW(hdr.hwndFrom, TCM_GETCURSEL, 0, 0);
            action(index, None);
            return true;
        }
    }
    if msg == WM_CAPTURECHANGED { DRAG.set(None); }
    false
}

fn action(index: isize, source: Option<(HWND, u32)>) {
    let id = IDS.with_borrow(|ids| ids.get(index as usize).cloned());
    let Some(id) = id else { return; };
    if BUSY.replace(true) { return; }
    let args = match source {
        Some((h, pid)) => vec!["move".into(), id, (h as usize).to_string(), pid.to_string()],
        None => vec!["switch".into(), id],
    };
    request(args, true);
}

pub unsafe fn press(h: HWND, x: i32, y: i32) {
    if TABS.get().is_null() || BUSY.get() { return; }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    DRAG.set(Some((h, pid, x, y)));
    SetCapture(SWWND.get());
}

pub unsafe fn release(sw: HWND, x: i32, y: i32) -> bool {
    let Some((window, pid, start_x, start_y)) = DRAG.take() else { return false; };
    ReleaseCapture();
    if (x - start_x).abs() < GetSystemMetrics(SM_CXDRAG).max(1) && (y - start_y).abs() < GetSystemMetrics(SM_CYDRAG).max(1) { return false; }
    let tabs = TABS.get();
    if !tabs.is_null() {
        let mut hit = TCHITTESTINFO { pt: POINT { x, y }, flags: 0 };
        MapWindowPoints(sw, tabs, &mut hit.pt, 1);
        let index = SendMessageW(tabs, TCM_HITTEST, 0, (&mut hit as *mut TCHITTESTINFO) as isize);
        action(index, Some((window, pid)));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::supported;
    #[test]
    fn desktop_tabs_preserve_order_current_selection_and_cleanup() {
        use super::*;
        unsafe {
            let sw = CreateWindowExW(0, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 640, 160, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            assert!(!sw.is_null());
            ACTIVE.set(true);
            place(sw, 640, 160);
            assert!(!LABEL.get().is_null());
            loaded(sw, Some(("id-b".into(), vec![("id-a".into(), "Work".into()), ("id-b".into(), "写真".into())])));
            let tabs = TABS.get();
            assert!(!tabs.is_null());
            assert_eq!(SendMessageW(tabs, TCM_GETITEMCOUNT, 0, 0), 2);
            assert_eq!(SendMessageW(tabs, TCM_GETCURSEL, 0, 0), 1);
            assert_eq!(IDS.with_borrow(|ids| ids.clone()), ["id-a", "id-b"]);
            clear();
            assert_eq!(IsWindow(tabs), 0);
            assert!(!active());
            DestroyWindow(sw);
        }
    }

    #[test]
    fn desktop_gestures_stop_at_each_end() {
        assert_eq!(super::neighbor(0, 3, true), Some(1));
        assert_eq!(super::neighbor(1, 3, false), Some(0));
        assert_eq!(super::neighbor(0, 3, false), None);
        assert_eq!(super::neighbor(2, 3, true), None);
        assert_eq!(super::neighbor(0, 0, true), None);
    }

    #[test]
    fn broker_abi_is_limited_to_known_build_families() {
        assert!(!supported(22631, 9999));
        assert!(!supported(26100, 2604));
        assert!(supported(26100, 2605));
        assert!(supported(26200, 8117));
        assert!(!supported(27000, 1));
    }
}
