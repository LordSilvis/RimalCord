use std::fs;
use std::path::Path;
use std::process::Command;

#[cfg(target_os = "macos")]
use anyhow::bail;
use anyhow::{Context, Result};
use phencord_common::{PhencordConfig, PhencordPaths};
use phencord_sigscan::patcher;
use phencord_sigscan::{locate_all, BinaryImage};
#[cfg(target_os = "windows")]
use phencord_updater::CURRENT_VERSION;
use phencord_updater::{
    current_discord_arch, current_discord_platform, download_and_extract_phoenix,
    fetch_phoenix_manifest,
};

use super::payload::resolve_bundled_binary;
use super::target::validate_phoenix_target;
use super::{launcher_name, loader_name, SigSummary};

pub fn scan_phoenix_binary(app_path: &Path) -> Result<SigSummary> {
    let target = validate_phoenix_target(app_path)?;
    let bytes = fs::read(&target.canon_exe)
        .with_context(|| format!("Failed to read {}", target.canon_exe.display()))?;
    let img = BinaryImage::from_bytes(&bytes)?;
    let r = locate_all(&img);

    let (ag_ok, ag_det) = match r.access_gate {
        Ok(g) => (true, format!("{} evaluator(s)", g.evaluator_rvas.len())),
        Err(e) => (false, e),
    };
    let (mt_ok, mt_det) = match r.mana_theme {
        Ok(m) => (
            m.semantic_get_mut_rva.is_some(),
            format!(
                "get_mut={:?}, {} refs",
                m.semantic_get_mut_rva.map(|v| format!("{v:#x}")),
                m.mana_theme_ref_rvas.len()
            ),
        ),
        Err(e) => (false, e),
    };
    let (gw_ok, gw_det) = match r.gateway {
        Ok(g) => (
            true,
            format!(
                "{} adopt, {} dispatch",
                g.socket_adopt_rvas.len(),
                g.dispatch_observer_rvas.len()
            ),
        ),
        Err(e) => (false, e),
    };
    let (st_ok, st_det) = match r.settings {
        Ok(s) => (true, format!("{} refs", s.desktop_phoenix_rvas.len())),
        Err(e) => (false, e),
    };

    Ok(SigSummary {
        format: format!("{:?}", r.format),
        arch: format!("{:?}", r.arch),
        function_count: r.function_count,
        access_gate_ok: ag_ok,
        access_gate_detail: ag_det,
        mana_theme_ok: mt_ok,
        mana_theme_detail: mt_det,
        gateway_ok: gw_ok,
        gateway_detail: gw_det,
        settings_ok: st_ok,
        settings_detail: st_det,
    })
}

fn ensure_starter_home() -> Result<PhencordPaths> {
    let paths = PhencordPaths::resolve()?;
    paths.ensure_dirs()?;
    if !paths.config_file.exists() {
        PhencordConfig::default().save(&paths.config_file)?;
    }
    if let Some(launcher) = resolve_bundled_binary(launcher_name()) {
        let _ = Command::new(launcher).arg("init").output();
    }
    Ok(paths)
}

pub fn install_phencord(phoenix_app: &Path, repair: bool) -> Result<String> {
    let target = validate_phoenix_target(phoenix_app)?;
    let paths = ensure_starter_home()?;
    if repair && paths.cache_dir.exists() {
        let _ = fs::remove_dir_all(&paths.cache_dir);
        let _ = fs::create_dir_all(&paths.cache_dir);
    }
    let loader = resolve_bundled_binary(loader_name())
        .context("rimalcord loader library was not found next to the installer")?;
    #[cfg(target_os = "macos")]
    {
        patcher::patch_install(&target.macos_bundle, &loader)
    }
    #[cfg(target_os = "windows")]
    {
        // rimalcord: your normal Discord is patched in place, its own shortcut already starts it,
        // so no extra "Discord Phoenix (rimalcord)" entry
        let official = target
            .canon_exe
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().starts_with("phoenix-"));
        // a running Discord (also the one in the tray) keeps its exe locked: close it and try a few times
        let mut tries = 0;
        let mut msg = loop {
            if official {
                close_official_discord(&target.canon_exe);
            }
            match patcher::patch_install(&target.canon_app, &loader) {
                Ok(m) => break m,
                Err(e) if official && tries < 6 => {
                    tries += 1;
                    log_retry(&e);
                    std::thread::sleep(std::time::Duration::from_millis(1000));
                }
                Err(e) if official => {
                    return Err(e.context(
                        "Discord is still running. Quit it from the tray (right-click the icon next to the clock, Quit Discord) and press Install again.",
                    ))
                }
                Err(e) => return Err(e),
            }
        };
        if official {
            msg.push_str(" (open Discord like always, rimalcord loads with it; after a Discord update press Repair)");
            return Ok(msg);
        }
        let launcher = resolve_bundled_binary(launcher_name());
        if let Err(e) = phencord_common::windows_shell::register_windows_installation(
            &target.canon_exe,
            &paths,
            CURRENT_VERSION,
            launcher.as_deref(),
        ) {
            msg.push_str(&format!(" (Windows shell registration skipped: {e})"));
        } else {
            msg.push_str(" (added to Control Panel & Start Menu)");
        }
        Ok(msg)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        patcher::patch_install(&target.canon_app, &loader)
    }
}

#[cfg(target_os = "windows")]
fn log_retry(e: &anyhow::Error) {
    eprintln!("rimalcord: patch attempt failed, retrying: {e:#}");
}

/// Closes every Discord process of this install (main, helpers, the updater) so its files unlock.
#[cfg(target_os = "windows")]
fn close_official_discord(exe: &Path) {
    let name = exe.file_name().and_then(|n| n.to_str()).unwrap_or("Discord.exe");
    let stem = name.trim_end_matches(".exe");
    // only Discord's own processes; other apps also ship an Update.exe, so that one is left alone
    for image in [name.to_owned(), format!("{stem} Helper*")] {
        let _ = Command::new("taskkill").args(["/F", "/T", "/IM", &image]).output();
    }
    std::thread::sleep(std::time::Duration::from_millis(1200));
}

/// Starts an official Discord the way its own shortcut does, through Update.exe when it is there.
#[cfg(target_os = "windows")]
fn launch_official(exe: &Path, safe_mode: bool) -> Option<Result<String>> {
    let dir = exe.parent()?;
    let is_official = dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().starts_with("phoenix-"));
    if !is_official {
        return None;
    }
    let update = dir.parent().map(|p| p.join("Update.exe"));
    let name = exe.file_name()?.to_string_lossy().into_owned();
    let mut cmd = match update.filter(|u| u.is_file()) {
        Some(u) => {
            let mut c = Command::new(u);
            c.arg("--processStart").arg(&name);
            c
        }
        None => Command::new(exe),
    };
    cmd.current_dir(dir).env("PHENCORD_SAFE_MODE", if safe_mode { "1" } else { "0" });
    Some(
        cmd.spawn()
            .map(|_| "Discord is starting. Give it a few seconds, the rimalcord section is in User Settings.".to_owned())
            .context("Failed to start Discord"),
    )
}

pub fn uninstall_phencord(phoenix_app: &Path) -> Result<String> {
    let target = validate_phoenix_target(phoenix_app)?;
    if let Ok(paths) = PhencordPaths::resolve() {
        let _ = fs::remove_dir_all(&paths.shadow_dir);
        let _ = fs::remove_dir_all(&paths.cache_dir);
    }
    #[cfg(target_os = "macos")]
    {
        patcher::unpatch_install(&target.macos_bundle)
    }
    #[cfg(target_os = "windows")]
    {
        let msg = patcher::unpatch_install(&target.canon_app)?;
        phencord_common::windows_shell::unregister_windows_installation();
        Ok(msg)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        patcher::unpatch_install(&target.canon_app)
    }
}

pub fn launch_phencord(phoenix_app: &Path, safe_mode: bool) -> Result<String> {
    let target = validate_phoenix_target(phoenix_app)?;

    #[cfg(target_os = "macos")]
    {
        if !safe_mode {
            let status = Command::new("/usr/bin/open")
                .arg("--")
                .arg(&target.macos_bundle)
                .status()
                .context("Failed to open application")?;
            if !status.success() {
                bail!("open exited with an error ({status})");
            }
            return Ok(format!("Opened {}", target.macos_bundle.display()));
        }
        let child = Command::new(&target.canon_exe)
            .env("PHENCORD_SAFE_MODE", "1")
            .spawn()
            .context("Failed to launch Discord Phoenix")?;
        Ok(format!(
            "Launched {} (pid={})",
            target.canon_exe.display(),
            child.id()
        ))
    }

    #[cfg(target_os = "windows")]
    {
        let launch_exe = phencord_common::windows_shell::strip_verbatim_prefix(&target.canon_exe);
        if patcher::is_patched(&launch_exe) {
            if let Some(res) = launch_official(&launch_exe, safe_mode) {
                return res;
            }
        }
        if !patcher::is_patched(&launch_exe) {
            if let Some(launcher) = resolve_bundled_binary("phencord.exe") {
                let mut cmd = Command::new(&launcher);
                cmd.arg("run").arg("--app").arg(&launch_exe);
                if safe_mode {
                    cmd.arg("--safe");
                }
                let child = cmd
                    .spawn()
                    .context("Failed to launch phencord.exe")?;
                return Ok(format!(
                    "Launched {} for {} (pid={})",
                    launcher.display(),
                    launch_exe.display(),
                    child.id()
                ));
            }
        }
        let child = Command::new(&launch_exe)
            .env("PHENCORD_SAFE_MODE", if safe_mode { "1" } else { "0" })
            .spawn()
            .context("Failed to launch Discord Phoenix")?;
        Ok(format!(
            "Launched {} (pid={})",
            launch_exe.display(),
            child.id()
        ))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let child = Command::new(&target.canon_exe)
            .env("PHENCORD_SAFE_MODE", if safe_mode { "1" } else { "0" })
            .spawn()
            .context("Failed to launch Discord Phoenix")?;
        Ok(format!(
            "Launched {} (pid={})",
            target.canon_exe.display(),
            child.id()
        ))
    }
}

pub fn download_official_phoenix() -> Result<(String, String)> {
    let paths = PhencordPaths::resolve()?;
    paths.ensure_dirs()?;
    let plat = current_discord_platform();
    let arch = current_discord_arch();
    let manifest = fetch_phoenix_manifest(plat, arch)?;
    let dest = paths.root.join("phoenix");
    download_and_extract_phoenix(&manifest, &dest)?;
    let target = {
        #[cfg(target_os = "macos")]
        {
            let inner = dest.join("Discord Development.app");
            if inner.exists() {
                inner
            } else {
                dest
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            dest
        }
    };
    Ok((manifest.version, target.display().to_string()))
}
