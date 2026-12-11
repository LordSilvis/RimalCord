//! rimalcord for the official Discord app with Phoenix switched on
//! (`%LOCALAPPDATA%\Discord\phoenix-<version>\Discord.exe`).
//!
//! Discord's own launcher checks the Phoenix files and falls back to the old app when they were changed,
//! so rimalcord never touches them. Instead the installer adds a "Discord Phoenix (rimalcord)" Start Menu
//! entry that starts Phoenix through rimalcord's launcher, which loads rimalcord into memory only.
//! The entry points at the Discord folder, so it keeps working after Discord updates Phoenix.

use std::fs;
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
use anyhow::Context;
#[cfg(target_os = "windows")]
use anyhow::Result;
use phencord_common::PhencordPaths;

const MARKER: &str = "official-installs.txt";

/// True for `...\phoenix-<version>\Discord*.exe`.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(super) fn is_official_exe(exe: &Path) -> bool {
    exe.parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().starts_with("phoenix-"))
}

fn key(root: &Path) -> String {
    let canon = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    canon.to_string_lossy().to_ascii_lowercase()
}

fn marker_file() -> Option<PathBuf> {
    PhencordPaths::resolve().ok().map(|p| p.root.join(MARKER))
}

/// Whether rimalcord was set up for this official Discord folder.
pub(super) fn is_marked(root: &Path) -> bool {
    let Some(file) = marker_file() else {
        return false;
    };
    let k = key(root);
    fs::read_to_string(file)
        .map(|s| s.lines().any(|l| l == k))
        .unwrap_or(false)
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn set_marked(root: &Path, on: bool) {
    let Some(file) = marker_file() else {
        return;
    };
    let k = key(root);
    let mut lines: Vec<String> = fs::read_to_string(&file)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty() && *l != k)
        .map(str::to_owned)
        .collect();
    if on {
        lines.push(k);
    }
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(file, lines.join("\n"));
}

/// Closes every process of this Discord (main window, tray, helpers) so nothing is half running.
#[cfg(target_os = "windows")]
pub(super) fn close_discord(exe: &Path) {
    let name = exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Discord.exe");
    let stem = name.trim_end_matches(".exe");
    // only Discord's own processes; other apps also ship an Update.exe, so that one is left alone
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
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
    // keep trying until Discord is really gone (it is often still sitting in the tray)
    for _ in 0..16 {
        for image in [name.to_owned(), format!("{stem} Helper*")] {
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/T", "/IM", &image])
                .creation_flags(NO_WINDOW)
                .output();
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        if !running() {
            break;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(700));
}

/// Older rimalcord versions patched Discord.exe in place. That broke Discord's own Phoenix switch,
/// so put the original file back if it is still patched.
#[cfg(target_os = "windows")]
fn restore_original(root: &Path, exe: &Path) -> Result<bool> {
    use phencord_sigscan::patcher;
    if !patcher::is_patched(exe) {
        return Ok(false);
    }
    let mut last = None;
    for _ in 0..6 {
        close_discord(exe);
        match patcher::unpatch_install(root) {
            Ok(_) => return Ok(true),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("unknown error")).context(
        "Could not put Discord's original Phoenix file back. Quit Discord from the tray (right-click the icon next to the clock, Quit Discord) and try again.",
    ))
}

#[cfg(target_os = "windows")]
pub(super) fn install_official(
    root: &Path,
    exe: &Path,
    paths: &PhencordPaths,
    loader: &Path,
) -> Result<String> {
    let restored = restore_original(root, exe)?;
    let launcher = super::payload::resolve_bundled_binary(super::launcher_name())
        .context("rimalcord launcher was not found next to the installer")?;
    phencord_common::windows_shell::register_official_launcher(
        paths,
        root,
        exe,
        &launcher,
        loader,
        super::loader_name(),
    )?;
    set_marked(root, true);
    // the extra Phoenix build "Download Phoenix" may have fetched is not needed with the real Discord
    let extra = paths.root.join("phoenix");
    if extra.is_dir()
        && paths
            .root
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("RimalcordPhoenix"))
    {
        let _ = fs::remove_dir_all(&extra);
    }
    // like Vencord: close Discord and open it again, now with rimalcord in it
    close_discord(exe);
    let started = launch_official(root, false).is_ok();
    let mut msg = String::from(if started {
        "rimalcord is installed and Discord is restarting with it now.\nNext time start Discord from \"Discord Phoenix (rimalcord)\" in the Start Menu. It keeps working after Discord updates."
    } else {
        "rimalcord is installed. Start Discord from \"Discord Phoenix (rimalcord)\" in the Start Menu. It keeps working after Discord updates."
    });
    if restored {
        msg.push_str("\nThe Discord file an older rimalcord had changed is back to original, so Discord's Phoenix switch works again.");
    }
    Ok(msg)
}

#[cfg(target_os = "windows")]
pub(super) fn uninstall_official(root: &Path, exe: &Path) -> Result<String> {
    restore_original(root, exe)?;
    set_marked(root, false);
    phencord_common::windows_shell::unregister_windows_installation();
    Ok("rimalcord is removed. Discord itself was never changed and starts normally.".to_owned())
}

/// Starts Phoenix through the launcher, the same way the Start Menu entry does.
#[cfg(target_os = "windows")]
pub(super) fn launch_official(root: &Path, safe_mode: bool) -> Result<String> {
    let installed = PhencordPaths::resolve()
        .ok()
        .map(|p| p.root.join("bin").join(super::launcher_name()))
        .filter(|p| p.is_file());
    let launcher = installed
        .or_else(|| super::payload::resolve_bundled_binary(super::launcher_name()))
        .context("rimalcord launcher not found. Press Install first.")?;
    let root = phencord_common::windows_shell::strip_verbatim_prefix(root);
    let mut cmd = std::process::Command::new(&launcher);
    cmd.arg(if safe_mode { "safe" } else { "run" })
        .arg("--app")
        .arg(&root);
    cmd.env("RIMALCORD_NO_BOX", "1");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().context("Failed to start Discord")?;
    // the launcher closes an open Discord, starts it with rimalcord and checks it stays up,
    // so wait for its answer instead of guessing
    for _ in 0..60 {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(
                    "Discord Phoenix is starting with rimalcord. Give it a few seconds.".to_owned(),
                );
            }
            anyhow::bail!(
                "Discord did not start with rimalcord.\n\n{}",
                launcher_log_tail()
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Ok("Discord Phoenix is starting with rimalcord. Give it a few seconds.".to_owned())
}

#[cfg(target_os = "windows")]
/// The last lines of launcher.log, so the installer can show why starting failed.
fn launcher_log_tail() -> String {
    let Ok(paths) = PhencordPaths::resolve() else {
        return String::new();
    };
    let text = std::fs::read_to_string(paths.logs_dir.join("launcher.log")).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(6)..].join("\n")
}
