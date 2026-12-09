//! The optional simple menu uses WinRust commands. Windows extensions run on demand in their own process.
use super::*;

pub(super) fn enabled(marker: &str) -> bool {
    env::var_os("APPDATA").is_some_and(|p| PathBuf::from(p).join(marker).is_file())
}

pub(super) fn simple(h: HWND, dir: &Path, paths: &[PathBuf], extra: &[(u32, &str)]) -> Option<u32> {
    if paths.is_empty() { return None; }
    let id = unsafe {
        let m = CreatePopupMenu();
        if m.is_null() { return None; }
        if paths.len() == 1 {
            menu::item(m, 1, "\u{E8E5}", t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开"), false);
        }
        menu::item(m, 2, "\u{E8C6}", t!("Вырезать", "Cut", ja: "切り取り", pt: "Recortar", zh: "剪切"), false);
        menu::item(m, 3, "\u{E8C8}", t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制"), false);
        menu::item(m, 4, "\u{E74D}", t!("Удалить", "Delete", ja: "削除", pt: "Excluir", zh: "删除"), false);
        if paths.len() == 1 {
            menu::item(m, 5, "\u{E946}", t!("Свойства", "Properties", ja: "プロパティ", pt: "Propriedades", zh: "属性"), false);
        }
        let hide_tools = enabled(winrust_common::EXPLORER_HIDE_TOOL_ACTIONS);
        for &(action, label) in extra {
            if !hide_tools || action == MENU_RENAME {
                menu::item(m, action as usize, "", label, false);
            }
        }
        menu::sep(m);
        menu::item(m, 6, "\u{E712}", t!("Меню Windows", "More Windows options", ja: "Windows のその他のオプション", pt: "Mais opções do Windows", zh: "更多 Windows 选项"), false);
        menu::track(h, m)
    };
    match id {
        1 => if let [p] = paths { unsafe { activate(h, p.clone(), p.is_dir()); } },
        2 | 3 => if let Err(e) = sh::clip_set(h, paths, id == 2) { warn(h, &e.to_string()); },
        4 => if let Err(e) = sh::fileop(h, sh::Op::Delete, paths, &dir.to_path_buf()) { warn(h, &e.to_string()); },
        5 => if let [p] = paths { properties(p); },
        6 => if let Err(e) = env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("--windows-file-menu").args(paths).spawn()) {
            warn(h, &e.to_string());
        },
        i if i > 0 => return Some(i as u32),
        _ => {}
    }
    None
}

unsafe extern "system" fn owner_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if matches!(msg, WM_INITMENUPOPUP | WM_MENUCHAR | WM_DRAWITEM | WM_MEASUREITEM)
            && let Some(result) = sh::menu_msg(msg, wp, lp) {
            return result;
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

pub(super) fn windows_menu(paths: Vec<PathBuf>) {
    if paths.is_empty() { return; }
    unsafe {
        sh::init();
        let inst = GetModuleHandleW(ptr::null());
        let class = w("WinRustShellMenuOwner");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(owner_proc), hInstance: inst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        let owner = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), ptr::null(), WS_POPUP,
            pt.x, pt.y, 1, 1, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
        if owner.is_null() { return; }
        ShowWindow(owner, SW_SHOW);
        SetForegroundWindow(owner);
        if let Err(e) = sh::show(owner, &paths, &[], true) { warn(owner, &e.to_string()); }
        // A shell verb may have placed an OLE data object on the clipboard.
        let _ = windows::Win32::System::Ole::OleFlushClipboard();
        DestroyWindow(owner);
    }
}
