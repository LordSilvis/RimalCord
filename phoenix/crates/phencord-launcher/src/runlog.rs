//! rimalcord: the launcher has no console window on Windows, so everything it does goes into
//! `<home>/logs/launcher.log`, and a failure also pops up a message box instead of vanishing silently.

use std::io::Write;

use phencord_common::PhencordPaths;

/// Appends one line to launcher.log (best effort, never fails the launch).
pub fn log(msg: &str) {
    let Ok(paths) = PhencordPaths::resolve() else {
        return;
    };
    let _ = std::fs::create_dir_all(&paths.logs_dir);
    let file = paths.logs_dir.join("launcher.log");
    // keep the file small: start over once it passes 256 KiB
    if std::fs::metadata(&file)
        .map(|m| m.len() > 256 * 1024)
        .unwrap_or(false)
    {
        let _ = std::fs::remove_file(&file);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{secs}] {msg}");
    }
}

/// Logs the error and, on Windows, shows it in a message box so the user actually sees it.
pub fn report_error(err: &anyhow::Error) {
    log(&format!("ERROR: {err:#}"));
    // the installer shows the error itself, so no second box when it started us
    #[cfg(target_os = "windows")]
    {
        if std::env::var_os("RIMALCORD_NO_BOX").is_none() {
            show_box(&format!(
        "rimalcord could not start Discord.\n\n{err:#}\n\nDetails are in %LOCALAPPDATA%\\RimalcordPhoenix\\logs\\launcher.log"
            ));
        }
    }
}

#[cfg(target_os = "windows")]
pub fn show_box(text: &str) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }
    let w = |s: &str| -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(Some(0))
            .collect()
    };
    let (t, c) = (w(text), w("rimalcord"));
    // SAFETY: both strings are NUL-terminated UTF-16 that live until the call returns; 0x10 = MB_ICONERROR.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), 0x10);
    }
}

/// Discord only runs once: if it is still open (often hidden in the tray), a new Discord.exe just
/// hands over to the old one and quits, and the old one has no rimalcord. So close it first and
/// wait until it is really gone.
#[cfg(target_os = "windows")]
pub fn close_running(exe: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let name = exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Discord.exe")
        .to_owned();
    let running = || {
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {name}"), "/NH"])
            .creation_flags(NO_WINDOW)
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_ascii_lowercase()
                    .contains(&name.to_ascii_lowercase())
            })
            .unwrap_or(false)
    };
    if !running() {
        log(&format!("{name} is not running"));
        return;
    }
    log(&format!("{name} is still running, closing it first"));
    for _ in 0..20 {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/T", "/IM", &name])
            .creation_flags(NO_WINDOW)
            .output();
        std::thread::sleep(std::time::Duration::from_millis(500));
        if !running() {
            log(&format!("{name} closed"));
            // give Discord a moment to let go of its single-instance lock
            std::thread::sleep(std::time::Duration::from_millis(700));
            return;
        }
    }
    log(&format!("{name} would not close, starting anyway"));
}
