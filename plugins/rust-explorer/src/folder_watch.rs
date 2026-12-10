//! Poll a native directory change notification from the file window's message loop.
//! A tab change closes the previous watch. Search results keep their own view.
use super::*;
use std::{cell::RefCell, collections::HashSet, os::windows::ffi::OsStrExt};
use windows_sys::Win32::{Storage::FileSystem::*, System::Threading::WaitForSingleObject};

pub(super) const TIMER: usize = 28;
struct Watch { dir: PathBuf, handle: HANDLE }
impl Drop for Watch {
    fn drop(&mut self) { unsafe { FindCloseChangeNotification(self.handle); } }
}
thread_local! { static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) }; }

pub(super) fn stop(window: HWND) {
    unsafe { KillTimer(window, TIMER); }
    WATCH.set(None);
}

pub(super) fn follow(window: HWND, dir: &Path) {
    if WATCH.with_borrow(|w| w.as_ref().is_some_and(|w| w.dir == dir)) { return; }
    stop(window);
    if !dir.is_dir() { return; }
    let path: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let handle = FindFirstChangeNotificationW(path.as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES);
        if handle != INVALID_HANDLE_VALUE {
            WATCH.set(Some(Watch { dir: dir.to_owned(), handle }));
            SetTimer(window, TIMER, 900, None);
        }
    }
}

pub(super) fn poll(window: HWND) {
    let list = ST.with_borrow(|s| s.list);
    if put(list, LVM_GETEDITCONTROL, 0, 0) != 0 || unsafe { !GetCapture().is_null() || GetKeyState(1) < 0 } { return; }
    let Some(handle) = WATCH.with_borrow(|w| w.as_ref().map(|w| w.handle)) else { return; };
    if unsafe { WaitForSingleObject(handle, 0) } != WAIT_OBJECT_0 { return; }
    if unsafe { FindNextChangeNotification(handle) } == 0 { stop(window); }
    let mut selected = HashSet::new();
    let mut i = put(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    while i >= 0 {
        if let Some(name) = ST.with_borrow(|s| s.rows.get(i as usize).map(|r| r.name.clone())) { selected.insert(name); }
        i = put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
    }
    let focus = put(list, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize);
    let focused = ST.with_borrow(|s| s.rows.get(focus as usize).map(|r| r.name.clone()));
    reload(window);
    let restore: Vec<_> = ST.with_borrow(|s| s.rows.iter().enumerate().filter(|(_, r)| !r.hdr).filter_map(|(i, row)| {
        let mut state = 0;
        if selected.contains(&row.name) { state |= LVIS_SELECTED; }
        if focused.as_ref() == Some(&row.name) { state |= LVIS_FOCUSED; }
        (state != 0).then_some((i, state))
    }).collect());
    for (i, state) in restore {
        let item = LVITEMW { state, stateMask: LVIS_SELECTED | LVIS_FOCUSED, ..unsafe { std::mem::zeroed() } };
        put(list, LVM_SETITEMSTATE, i, &item as *const _ as isize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_file_signals_folder_watch_and_stopping_releases_it() {
        unsafe {
            let window = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_POPUP, 0,0,1,1,ptr::null_mut(),ptr::null_mut(),ptr::null_mut(),ptr::null());
            assert!(!window.is_null());
            let dir = std::env::temp_dir().join(format!("winrust-folder-watch-{}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            follow(window, &dir);
            let handle = WATCH.with_borrow(|w| w.as_ref().unwrap().handle);
            let file = dir.join("new file.txt");
            fs::write(&file, "sample").unwrap();
            assert_eq!(WaitForSingleObject(handle, 2000), WAIT_OBJECT_0);
            stop(window);
            assert!(WATCH.with_borrow(Option::is_none));
            fs::remove_file(file).unwrap();
            fs::remove_dir(dir).unwrap();
            DestroyWindow(window);
        }
    }
}
