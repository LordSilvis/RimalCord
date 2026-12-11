//! "Remove everything": takes rimalcord out of every Discord it finds and deletes all of its data
//! (settings, themes, plugins, logs, the downloaded Phoenix build, the classic build, the Start Menu entry).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use phencord_common::PhencordPaths;

use super::classic::{classic_dist_dir, collect_classic_snapshot, uninstall_classic};
use super::ops::uninstall_phencord;
use super::target::find_all_phoenix_installs;

/// Only ever delete folders that are clearly ours.
pub(super) fn is_our_folder(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        ["RimalcordPhoenix", "rimalcord-phoenix", "Rimalcord"]
            .iter()
            .any(|ours| n.eq_ignore_ascii_case(ours))
    })
}

fn remove_dir(p: &Path, log: &mut Vec<String>) {
    if !p.exists() {
        return;
    }
    if !is_our_folder(p) {
        log.push(format!("Skipped {} (not a rimalcord folder)", p.display()));
        return;
    }
    // Windows keeps files locked for a moment after a program closes, so try a few times
    let mut last = None;
    for _ in 0..6 {
        match fs::remove_dir_all(p) {
            Ok(()) => {
                log.push(format!("Deleted {}", p.display()));
                return;
            }
            Err(e) => last = Some(e),
        }
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    let err = last.map(|e| e.to_string()).unwrap_or_default();
    if delete_later(p) {
        log.push(format!(
            "{} is still in use, it gets deleted as soon as you close this installer",
            p.display()
        ));
    } else {
        log.push(format!("Could not delete {}: {err}", p.display()));
    }
}

/// Last resort: a hidden helper waits until this installer has closed, then deletes the folder.
#[cfg(target_os = "windows")]
fn delete_later(p: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    let script = format!("ping -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\"", p.display());
    std::process::Command::new("cmd")
        .args(["/C", &script])
        .creation_flags(0x0800_0000 | 0x0000_0008) // no window, detached
        .spawn()
        .is_ok()
}

#[cfg(not(target_os = "windows"))]
fn delete_later(_p: &Path) -> bool {
    false
}

/// Nothing of ours may still be running while its files get deleted.
#[cfg(target_os = "windows")]
fn close_everything() {
    use std::os::windows::process::CommandExt;
    for exe in [
        "Discord.exe",
        "DiscordPTB.exe",
        "DiscordCanary.exe",
        "DiscordDevelopment.exe",
    ] {
        super::official::close_discord(Path::new(exe));
    }
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/IM", "phencord.exe"])
        .creation_flags(0x0800_0000)
        .output();
}

pub fn remove_everything() -> Result<String> {
    let mut log = Vec::new();
    #[cfg(target_os = "windows")]
    close_everything();

    for inst in find_all_phoenix_installs()
        .into_iter()
        .filter(|i| i.is_patched && !i.is_managed)
    {
        match uninstall_phencord(Path::new(&inst.path)) {
            Ok(_) => log.push(format!("Removed rimalcord from {}", inst.path)),
            Err(e) => log.push(format!(
                "Could not remove rimalcord from {}: {e}",
                inst.path
            )),
        }
    }
    if let Ok(snap) = collect_classic_snapshot() {
        for inst in snap.installs.into_iter().filter(|i| i.is_patched) {
            match uninstall_classic(Path::new(&inst.path)) {
                Ok(_) => log.push(format!("Removed rimalcord from {}", inst.path)),
                Err(e) => log.push(format!(
                    "Could not remove rimalcord from {}: {e}",
                    inst.path
                )),
            }
        }
    }

    #[cfg(target_os = "windows")]
    phencord_common::windows_shell::unregister_windows_installation();

    // the phoenix home also holds the downloaded Phoenix build
    if let Ok(paths) = PhencordPaths::resolve() {
        remove_dir(&paths.root, &mut log);
    }
    if let Some(classic_home) = classic_dist_dir()
        .ok()
        .and_then(|d| d.parent().map(PathBuf::from))
    {
        remove_dir(&classic_home, &mut log);
    }

    if log.is_empty() {
        log.push("Nothing to remove, rimalcord was not on this computer.".to_owned());
    }
    Ok(log.join("\n"))
}
