//! The optional simple menu uses WinRust commands. Windows extensions run on demand in their own process.
use super::*;

const CUSTOM_FIRST: i32 = 100;
const MAX_COMMANDS: usize = 64;

struct MenuCommand {
    label: String,
    program: PathBuf,
    args: Vec<String>,
}

impl MenuCommand {
    fn from_json(value: &serde_json::Value) -> Option<Self> {
        let args = match value.get("args") {
            None => Vec::new(),
            Some(list) => list.as_array()?.iter().map(|arg| arg.as_str().map(str::to_owned)).collect::<Option<_>>()?,
        };
        let entry = Self { label: value.get("label")?.as_str()?.into(), program: value.get("program")?.as_str()?.into(), args };
        entry.valid().then_some(entry)
    }

    fn valid(&self) -> bool {
        !self.label.trim().is_empty() && !self.label.chars().any(char::is_control)
            && self.program.is_absolute()
            && self.program.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    }

    fn build(&self, dir: &Path, paths: &[PathBuf]) -> std::process::Command {
        let mut command = std::process::Command::new(&self.program);
        for arg in &self.args {
            match arg.as_str() {
                "@sel.paths" => { command.args(paths); }
                "@sel.path" => { command.arg(&paths[0]); }
                "@sel.dir" => { command.arg(if paths[0].is_dir() { &paths[0] } else { paths[0].parent().unwrap_or(dir) }); }
                _ => { command.arg(arg); }
            }
        }
        command
    }
}

fn custom_commands() -> Vec<MenuCommand> {
    use std::io::Read;
    if winrust_common::proc::token_elevation() != Some(false) { return Vec::new(); }
    let Some(profile) = env::var_os("APPDATA") else { return Vec::new(); };
    let Ok(file) = fs::File::open(PathBuf::from(profile).join(r"WinRust\file-menu.json")) else { return Vec::new(); };
    let mut bytes = Vec::new();
    const LIMIT: u64 = 65536;
    if file.take(LIMIT + 1).read_to_end(&mut bytes).is_err() || bytes.len() > LIMIT as usize { return Vec::new(); }
    serde_json::from_slice::<Vec<serde_json::Value>>(&bytes).unwrap_or_default()
        .iter().filter_map(MenuCommand::from_json).take(MAX_COMMANDS).collect()
}

pub(super) fn enabled(marker: &str) -> bool {
    env::var_os("APPDATA").is_some_and(|p| PathBuf::from(p).join(marker).is_file())
}

pub(super) fn simple(h: HWND, dir: &Path, paths: &[PathBuf], extra: &[(u32, &str)]) -> Option<u32> {
    if paths.is_empty() { return None; }
    let custom = custom_commands();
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
        if !custom.is_empty() {
            menu::sep(m);
            for (index, item) in custom.iter().enumerate() {
                menu::item(m, CUSTOM_FIRST as usize + index, "", &item.label, false);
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
        i if (CUSTOM_FIRST..CUSTOM_FIRST + custom.len() as i32).contains(&i) => {
            let item = &custom[(i - CUSTOM_FIRST) as usize];
            if let Err(e) = item.build(dir, paths).spawn() { warn(h, &format!("{}: {e}", item.label)); }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_paths_remain_individual_arguments() {
        let entry = MenuCommand {
            label: "Editor".into(),
            program: PathBuf::from(r"C:\Apps\Editor.exe"),
            args: ["--new-window", "@sel.paths", "@sel.dir", "@sel.path"].map(str::to_owned).to_vec(),
        };
        let dir = Path::new(r"C:\Selected");
        let paths = [dir.join("a & b.txt"), dir.join("second file.txt")];
        assert!(entry.valid());
        let cmd = entry.build(dir, &paths);
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, [std::ffi::OsStr::new("--new-window"), paths[0].as_os_str(), paths[1].as_os_str(), dir.as_os_str(), paths[0].as_os_str()]);
        assert!(!MenuCommand { program: "editor.exe".into(), ..entry }.valid());
    }
}
