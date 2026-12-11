use std::env;
use std::fs;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use phencord_common::PhencordPaths;
use phencord_sigscan::patcher;
use phencord_updater::{BUILD_CHANNEL, BUILD_COMMIT, CURRENT_VERSION};

use super::payload::has_bundled_loader;
use super::{DetectedInstall, EnvSnapshot};

#[derive(Clone, Debug)]
pub struct ValidatedPhoenixTarget {
    #[cfg(not(target_os = "macos"))]
    pub canon_app: PathBuf,
    pub canon_exe: PathBuf,
    #[cfg(target_os = "macos")]
    pub macos_bundle: PathBuf,
}

fn read_magic(path: &Path) -> Result<[u8; 4]> {
    let mut f = fs::File::open(path)
        .with_context(|| format!("Failed to open file {}", path.display()))?;
    let mut magic = [0u8; 4];
    let n = f.read(&mut magic)?;
    if n < 4 {
        bail!("File {} is too small to be a valid executable", path.display());
    }
    Ok(magic)
}

#[cfg(target_os = "macos")]
fn is_macho_magic(magic: [u8; 4]) -> bool {
    let le = u32::from_le_bytes(magic);
    matches!(le, 0xfeed_facf | 0xcffa_edfe | 0xcafe_babe | 0xbeba_feca)
}

/// Strictly validates that `app_path` refers to a genuine Discord Phoenix / Discord Development
/// bundle or executable, blocking arbitrary binaries, scripts, and symlink tricks.
pub fn validate_phoenix_target(app_path: &Path) -> Result<ValidatedPhoenixTarget> {
    if app_path.as_os_str().is_empty() {
        bail!("Discord Phoenix path is empty");
    }
    if app_path.to_string_lossy().contains('\0') {
        bail!("Invalid Discord Phoenix path");
    }
    for comp in app_path.components() {
        if matches!(comp, Component::ParentDir) {
            bail!(
                "Discord Phoenix path cannot contain '..': {}",
                app_path.display()
            );
        }
    }

    let canon_app = fs::canonicalize(app_path)
        .with_context(|| format!("Discord Phoenix path not found: {}", app_path.display()))?;
    let exe = patcher::resolve_executable(&canon_app)?;
    let canon_exe = fs::canonicalize(&exe)
        .with_context(|| format!("Executable not found: {}", exe.display()))?;

    if !canon_exe.is_file() {
        bail!("Target path is not a regular file: {}", canon_exe.display());
    }
    if canon_app.is_dir() && !canon_exe.starts_with(&canon_app) {
        bail!(
            "Executable {} escapes target directory {}",
            canon_exe.display(),
            canon_app.display()
        );
    }

    let exe_name = canon_exe
        .file_name()
        .and_then(|n| n.to_str())
        .context("Invalid executable filename")?;

    #[cfg(target_os = "macos")]
    {
        if !matches!(exe_name, "Discord Development" | "Discord") {
            bail!(
                "Only Discord Phoenix / Discord Development apps are allowed (got '{}')",
                exe_name
            );
        }
        let macos_dir = canon_exe
            .parent()
            .filter(|p| p.file_name().and_then(|n| n.to_str()) == Some("MacOS"))
            .context("Executable must reside inside Contents/MacOS of a .app bundle")?;
        let contents_dir = macos_dir
            .parent()
            .filter(|p| p.file_name().and_then(|n| n.to_str()) == Some("Contents"))
            .context("Invalid .app bundle structure (missing Contents)")?;
        let bundle_dir = contents_dir
            .parent()
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
            .context("Executable must reside inside a .app bundle")?;
        let bundle_name = bundle_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !bundle_name.starts_with("discord") {
            bail!(
                "Only Discord*.app bundles are allowed (got '{}')",
                bundle_dir.display()
            );
        }
        if !contents_dir.join("Info.plist").is_file() {
            bail!("Missing Contents/Info.plist in {}", bundle_dir.display());
        }
        let magic = read_magic(&canon_exe)?;
        if !is_macho_magic(magic) {
            bail!(
                "File {} is not a valid Mach-O executable",
                canon_exe.display()
            );
        }
        let macos_bundle = bundle_dir.to_path_buf();
        Ok(ValidatedPhoenixTarget {
            canon_exe,
            macos_bundle,
        })
    }

    #[cfg(target_os = "windows")]
    {
        // rimalcord: the official Discord keeps Phoenix in %LOCALAPPDATA%\Discord\phoenix-<version>\Discord.exe
        let in_phoenix_dir = canon_exe
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().starts_with("phoenix-"));
        let official = in_phoenix_dir
            && ["Discord.exe", "DiscordPTB.exe", "DiscordCanary.exe"]
                .iter()
                .any(|n| exe_name.eq_ignore_ascii_case(n));
        if !official
            && !exe_name.eq_ignore_ascii_case("DiscordDevelopment.exe")
            && !exe_name.eq_ignore_ascii_case("DiscordPhoenix.exe")
        {
            bail!(
                "Only Discord Phoenix is allowed: Discord.exe in a phoenix-* folder, DiscordDevelopment.exe or DiscordPhoenix.exe (got '{}')",
                exe_name
            );
        }
        let magic = read_magic(&canon_exe)?;
        if &magic[..2] != b"MZ" {
            bail!(
                "File {} is not a valid PE executable",
                canon_exe.display()
            );
        }
        Ok(ValidatedPhoenixTarget {
            canon_app,
            canon_exe,
        })
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if !matches!(exe_name, "DiscordDevelopment" | "DiscordPhoenix" | "discord-phoenix") {
            bail!(
                "Only discord-phoenix / DiscordDevelopment / DiscordPhoenix is allowed (got '{}')",
                exe_name
            );
        }
        let magic = read_magic(&canon_exe)?;
        let is_elf = &magic == b"\x7fELF";
        let is_phencord_wrapper = if !is_elf {
            let orig = canon_exe.with_extension("phencord-orig");
            orig.is_file()
                && read_magic(&orig).is_ok_and(|m| &m == b"\x7fELF")
                && fs::read_to_string(&canon_exe)
                    .is_ok_and(|s| s.starts_with("#!/bin/sh\n") && s.contains("libphencord.so"))
        } else {
            false
        };
        if !is_elf && !is_phencord_wrapper {
            bail!(
                "File {} is not a valid Discord Phoenix ELF binary",
                canon_exe.display()
            );
        }
        Ok(ValidatedPhoenixTarget {
            canon_app,
            canon_exe,
        })
    }
}

/// The newest `phoenix-<version>` folder inside an official Discord install folder.
#[cfg(target_os = "windows")]
fn newest_phoenix_dir(root: &Path) -> Option<PathBuf> {
    let key = |p: &Path| -> Vec<u64> {
        p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| n["phoenix-".len()..].split('.').map(|x| x.parse().unwrap_or(0)).collect())
            .unwrap_or_default()
    };
    fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_ascii_lowercase().starts_with("phoenix-"))
        })
        .max_by_key(|p| key(p.as_path()))
}

/// Every DiscordPhoenix.exe / DiscordDevelopment.exe up to `depth` folders below `root`.
#[cfg(target_os = "windows")]
fn find_phoenix_exes(root: &Path, depth: u32) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(root) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() && depth > 0 {
            out.extend(find_phoenix_exes(&p, depth - 1));
        } else if ft.is_file() {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            if n == "discordphoenix.exe" || n == "discorddevelopment.exe" {
                out.push(p);
            }
        }
    }
    out
}

pub fn find_all_phoenix_installs() -> Vec<DetectedInstall> {
    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let mut push_if_valid = |label: &str, path: PathBuf, is_managed: bool| {
        if !path.exists() || validate_phoenix_target(&path).is_err() {
            return;
        }
        let canon = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if seen.insert(canon) {
            // rimalcord: the official Discord is never patched on disk, it is marked as set up instead
            let patched = patcher::is_patched(&path) || super::official::is_marked(&path);
            found.push(DetectedInstall {
                label: label.to_owned(),
                path: path.display().to_string(),
                is_patched: patched,
                is_managed,
            });
        }
    };

    if let Ok(paths) = PhencordPaths::resolve() {
        let managed = paths.root.join("phoenix");
        #[cfg(target_os = "macos")]
        {
            let inner = managed.join("Discord Development.app");
            if inner.exists() {
                push_if_valid("Discord Phoenix (Downloaded)", inner, true);
            } else {
                push_if_valid("Discord Phoenix (Downloaded)", managed, true);
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            push_if_valid("Discord Phoenix (Downloaded)", managed, true);
        }
    }

    #[cfg(target_os = "macos")]
    {
        push_if_valid(
            "Discord Development (Phoenix)",
            PathBuf::from("/Applications/Discord Development.app"),
            false,
        );
        push_if_valid(
            "Discord Phoenix",
            PathBuf::from("/Applications/Discord Phoenix.app"),
            false,
        );
        if let Some(home) = env::var_os("HOME").filter(|h| !h.is_empty()) {
            let home = PathBuf::from(home);
            push_if_valid(
                "Discord Development (User)",
                home.join("Applications/Discord Development.app"),
                false,
            );
            push_if_valid(
                "Discord Phoenix (User)",
                home.join("Applications/Discord Phoenix.app"),
                false,
            );
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(local) = env::var_os("LOCALAPPDATA").filter(|l| !l.is_empty()) {
            let local = PathBuf::from(local);
            let dev_dir = local.join("DiscordDevelopment");
            push_if_valid(
                "Discord Development (Phoenix)",
                dev_dir.join("DiscordDevelopment.exe"),
                false,
            );
            if let Ok(rd) = fs::read_dir(&dev_dir) {
                let mut app_dirs: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.is_dir()
                            && p.file_name()
                                .and_then(|n| n.to_str())
                                .is_some_and(|n| n.starts_with("app-"))
                    })
                    .collect();
                app_dirs.sort();
                app_dirs.reverse();
                for dir in app_dirs {
                    push_if_valid(
                        "Discord Development (Phoenix)",
                        dir.join("DiscordDevelopment.exe"),
                        false,
                    );
                }
            }
            push_if_valid(
                "Discord Phoenix",
                local.join("DiscordPhoenix/DiscordDevelopment.exe"),
                false,
            );
            // rimalcord: the official Discord with Phoenix switched on keeps the Phoenix binary
            // somewhere inside its own folder, so look a few levels deep there too
            for (dir, label, exe) in [
                ("Discord", "Discord", "Discord.exe"),
                ("DiscordPTB", "Discord PTB", "DiscordPTB.exe"),
                ("DiscordCanary", "Discord Canary", "DiscordCanary.exe"),
            ] {
                // the whole Discord folder, not one phoenix-<version> folder: it keeps working after updates
                let root = local.join(dir);
                if let Some(ver_dir) = newest_phoenix_dir(&root) {
                    if !ver_dir.join(exe).is_file() {
                        continue;
                    }
                    let ver = ver_dir
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n["phoenix-".len()..].to_owned())
                        .unwrap_or_default();
                    push_if_valid(&format!("{label} (Phoenix {ver})"), root, false);
                }
            }
            for exe in find_phoenix_exes(&local.join("DiscordPhoenix"), 3) {
                push_if_valid("Discord Phoenix", exe, false);
            }
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(home) = env::var_os("HOME").filter(|h| !h.is_empty()) {
            let home = PathBuf::from(home);
            for rel in [
                ".local/opt/discord-phoenix/bin/discord-phoenix",
                ".local/opt/discord-phoenix/bin/DiscordDevelopment",
                ".local/share/discord-phoenix/bin/discord-phoenix",
            ] {
                push_if_valid("Discord Phoenix", home.join(rel), false);
            }
        }
        push_if_valid(
            "Discord Phoenix",
            PathBuf::from("/opt/discord-phoenix/bin/discord-phoenix"),
            false,
        );
        push_if_valid(
            "Discord Development",
            PathBuf::from("/opt/discord-development/DiscordDevelopment"),
            false,
        );
    }

    // rimalcord: when your real Discord with Phoenix is there, hide the extra Phoenix build that
    // "Download Phoenix" fetched, so nobody installs into the wrong Discord by accident
    let has_real = found.iter().any(|d| !d.is_managed && d.label.contains("(Phoenix "));
    if has_real {
        found.retain(|d| !d.is_managed);
    }

    found
}

pub fn collect_snapshot() -> Result<EnvSnapshot> {
    let paths = PhencordPaths::resolve()?;
    Ok(EnvSnapshot {
        version: CURRENT_VERSION.to_owned(),
        build: BUILD_COMMIT.chars().take(7).collect(),
        channel: BUILD_CHANNEL.to_owned(),
        os: env::consts::OS.to_owned(),
        arch: env::consts::ARCH.to_owned(),
        phencord_home: paths.root.display().to_string(),
        installs: find_all_phoenix_installs(),
        has_loader: has_bundled_loader(),
    })
}
