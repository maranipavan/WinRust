//! Optional Start button icon. Only the selected .ico is copied into this user's profile.
use super::*;
use std::os::windows::ffi::{OsStrExt, OsStringExt};

thread_local! {
    static ICON: Cell<Option<HICON>> = const { Cell::new(None) };
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\start.ico"))
}

unsafe fn load(path: &std::path::Path) -> HICON {
    let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    LoadImageW(null_mut(), path.as_ptr(), IMAGE_ICON, 0, 0, LR_LOADFROMFILE) as HICON
}

pub(super) unsafe fn paint(dc: HDC, cx: i32, mid: i32, tile: i32) {
    let icon = ICON.get().unwrap_or_else(|| {
        let h = file().map_or(null_mut(), |p| load(&p));
        ICON.set(Some(h));
        h
    });
    let gap = sc(1).max(1);
    if !icon.is_null() {
        let half = tile + gap;
        DrawIconEx(
            dc,
            cx - half,
            mid - half,
            icon,
            2 * half,
            2 * half,
            0,
            null_mut(),
            DI_NORMAL,
        );
        return;
    }
    let tint = [
        mix(pal().accent, pal().text, 0.35),
        mix(pal().accent, pal().text, 0.15),
        mix(pal().accent, pal().text, 0.15),
        pal().accent,
    ];
    for (k, (dx, dy)) in [(-1, -1), (0, -1), (-1, 0), (0, 0)].into_iter().enumerate() {
        let (x, y) = (
            cx + if dx < 0 { -tile - gap } else { gap },
            mid + if dy < 0 { -tile - gap } else { gap },
        );
        fill(
            dc,
            RECT {
                left: x,
                top: y,
                right: x + tile,
                bottom: y + tile,
            },
            tint[k],
            sc(3),
        );
    }
}

pub(super) fn custom() -> bool {
    file().is_some_and(|p| p.is_file())
}

unsafe fn reload() {
    if let Some(h) = ICON.take()
        && !h.is_null()
    {
        DestroyIcon(h);
    }
    second::invalidate();
    settings::relook(false);
}

pub(super) unsafe fn reset() -> std::io::Result<()> {
    if let Some(p) = file()
        && let Err(e) = std::fs::remove_file(p)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e);
    }
    reload();
    Ok(())
}

pub(super) unsafe fn choose(owner: HWND) -> std::io::Result<()> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let filter = wide("Icons (*.ico)\0*.ico\0");
    let mut buf = vec![0u16; 32768];
    let mut picker: OPENFILENAMEW = zeroed();
    picker.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    picker.hwndOwner = owner;
    picker.lpstrFilter = filter.as_ptr();
    picker.lpstrFile = buf.as_mut_ptr();
    picker.nMaxFile = buf.len() as u32;
    picker.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
    if GetOpenFileNameW(&mut picker) == 0 {
        return Ok(());
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let src = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
    let dst = file().ok_or_else(|| std::io::Error::other("APPDATA is unavailable"))?;
    if src == dst {
        return Ok(());
    }
    if std::fs::metadata(&src)?.len() > 4 * 1024 * 1024 {
        return Err(std::io::Error::other("Icon exceeds 4 MiB"));
    }
    let h = load(&src);
    if h.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    DestroyIcon(h);
    std::fs::create_dir_all(dst.parent().unwrap())?;
    let tmp = dst.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::copy(src, &tmp)?;
    std::fs::rename(tmp, dst)?;
    reload();
    Ok(())
}
