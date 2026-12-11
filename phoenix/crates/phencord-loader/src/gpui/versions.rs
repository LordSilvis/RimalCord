//! rimalcord: install any released version from the Updater tab (upgrade or downgrade).

use std::fs;
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use phencord_common::PhencordPaths;
use phencord_updater::{download_verified_release_asset, list_versions, release_for_version, ReleaseInfo};

use crate::native_input;

use super::state::set_notice;

/// None = not asked yet, Some(Err) = couldn't load, Some(Ok) = the list, newest first
pub(super) static VERSIONS: Mutex<Option<Result<Vec<String>, String>>> = Mutex::new(None);
/// the version picked in the dropdown
pub(super) static PICKED: Mutex<Option<String>> = Mutex::new(None);
static LOADING: Mutex<bool> = Mutex::new(false);

/// Loads the version list once, in the background.
pub(super) fn ensure_versions_loaded() {
    if VERSIONS.lock().unwrap_or_else(PoisonError::into_inner).is_some() {
        return;
    }
    {
        let mut l = LOADING.lock().unwrap_or_else(PoisonError::into_inner);
        if *l {
            return;
        }
        *l = true;
    }
    std::thread::spawn(|| {
        let res = list_versions().map_err(|e| format!("{e:#}"));
        *VERSIONS.lock().unwrap_or_else(PoisonError::into_inner) = Some(res);
        *LOADING.lock().unwrap_or_else(PoisonError::into_inner) = false;
        native_input::schedule_ui_refresh();
    });
}

pub(super) fn reload_versions() {
    *VERSIONS.lock().unwrap_or_else(PoisonError::into_inner) = None;
    ensure_versions_loaded();
}

fn launch(paths: &PhencordPaths, rel: &ReleaseInfo) -> Result<(), String> {
    let (asset_name, bytes) =
        download_verified_release_asset(rel).map_err(|e| format!("{e:#}"))?;
    fs::create_dir_all(&paths.cache_dir).map_err(|e| e.to_string())?;
    let dest = paths
        .resolve_contained(&format!("cache/{asset_name}"))
        .ok_or_else(|| format!("refusing unsafe cache path for {asset_name}"))?;
    if fs::symlink_metadata(&dest).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("refusing to overwrite symlink at {}", dest.display()));
    }
    let final_dest = match fs::write(&dest, &bytes) {
        Ok(()) => dest,
        Err(_) => {
            // On Windows the previous cached installer .exe may still be running/locked;
            // fall back to a unique PID-suffixed copy inside cache/.
            let alt_name = format!("{}-{asset_name}", std::process::id());
            let alt = paths
                .resolve_contained(&format!("cache/{alt_name}"))
                .ok_or_else(|| format!("refusing unsafe cache path for {alt_name}"))?;
            fs::write(&alt, &bytes).map_err(|e| e.to_string())?;
            alt
        }
    };
    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/bin/open")
            .arg("--")
            .arg(&final_dest)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "windows")]
    {
        let clean = phencord_common::windows_shell::strip_verbatim_prefix(&final_dest);
        Command::new(&clean).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&final_dest, fs::Permissions::from_mode(0o755));
        Command::new(&final_dest)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Downloads the picked version's verified installer and starts it.
pub(super) fn spawn_install_version(paths: &PhencordPaths) {
    let Some(tag) = PICKED.lock().unwrap_or_else(PoisonError::into_inner).clone() else {
        set_notice("Pick a version first.");
        return;
    };
    let paths = paths.clone();
    set_notice(format!("Downloading the verified RimalCord {tag} installer..."));
    std::thread::spawn(move || {
        let res = release_for_version(&tag)
            .map_err(|e| format!("{e:#}"))
            .and_then(|rel| launch(&paths, &rel));
        match res {
            Ok(()) => set_notice(format!("Started the RimalCord {tag} installer. Press Install there, then restart Discord.")),
            Err(e) => {
                log::warn!("updater: installing {tag} failed: {e}");
                set_notice(format!("Couldn't install {tag}: {e}"));
            }
        }
        native_input::schedule_ui_refresh();
    });
}
