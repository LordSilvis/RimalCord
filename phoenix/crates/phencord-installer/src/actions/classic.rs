//! rimalcord for the classic (Electron) Discord app.
//!
//! Same idea as the Vencord installer, written for this installer: download the classic build
//! (patcher.js, preload.js, renderer.js, renderer.css) from rimals.wtf into the rimalcord folder,
//! rename Discord's `resources/app.asar` to `_app.asar` and put a tiny `app.asar` in its place
//! that loads our patcher. Uninstalling puts the original back.

use std::env;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// Where the classic build lives, served from the private repo by rimals.wtf.
pub(super) const CLASSIC_RELEASE_URL: &str =
    "https://www.rimals.wtf/api/rimalcord/releases/tags/devbuild";
const DIST_FILES: [&str; 4] = ["patcher.js", "preload.js", "renderer.js", "renderer.css"];
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct ClassicInstall {
    pub label: String,
    /// the `resources` folder that holds `app.asar`
    pub path: String,
    pub is_patched: bool,
    pub is_flatpak: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ClassicSnapshot {
    pub installs: Vec<ClassicInstall>,
    pub dist_dir: String,
    pub has_build: bool,
}

fn branch_label(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if n.ends_with("canary") {
        "Discord Canary"
    } else if n.ends_with("ptb") {
        "Discord PTB"
    } else if n.ends_with("development") {
        "Discord Development"
    } else {
        "Discord"
    }
}

pub(super) fn is_valid_resources(dir: &Path) -> bool {
    dir.join("app.asar").exists()
}

pub(super) fn is_patched_resources(dir: &Path) -> bool {
    dir.join("_app.asar").exists()
}

/// `<config>/Rimalcord/dist`, the same folder the classic mod's own updater writes to.
pub fn classic_dist_dir() -> Result<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    let base = base.context("Could not find your config folder")?;
    Ok(base.join("Rimalcord").join("dist"))
}

/// The newest `app-*/resources` inside a Squirrel install folder (Windows, and the newer Linux layout).
pub(super) fn newest_app_resources(root: &Path) -> Option<PathBuf> {
    let mut best: Option<PathBuf> = None;
    for e in fs::read_dir(root).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("app-") {
            continue;
        }
        let res = e.path().join("resources");
        if is_valid_resources(&res) && best.as_ref().is_none_or(|b| res > *b) {
            best = Some(res);
        }
    }
    best
}

fn push(list: &mut Vec<ClassicInstall>, label: &str, res: PathBuf, is_flatpak: bool) {
    let path = res.to_string_lossy().into_owned();
    if list.iter().any(|i| i.path == path) {
        return;
    }
    list.push(ClassicInstall {
        label: if is_flatpak {
            format!("{label} (Flatpak)")
        } else {
            label.to_owned()
        },
        is_patched: is_patched_resources(&res),
        is_flatpak,
        path,
    });
}

#[cfg(target_os = "windows")]
fn find_installs() -> Vec<ClassicInstall> {
    let mut out = Vec::new();
    let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return out;
    };
    for name in [
        "Discord",
        "DiscordPTB",
        "DiscordCanary",
        "DiscordDevelopment",
    ] {
        if let Some(res) = newest_app_resources(&local.join(name)) {
            push(&mut out, branch_label(name), res, false);
        }
    }
    out
}

#[cfg(not(target_os = "windows"))]
fn find_installs() -> Vec<ClassicInstall> {
    find_installs_in(&env::var("HOME").unwrap_or_default())
}

#[cfg(not(target_os = "windows"))]
pub(super) fn find_installs_in(home: &str) -> Vec<ClassicInstall> {
    const NAMES: [&str; 15] = [
        "Discord",
        "DiscordPTB",
        "DiscordCanary",
        "DiscordDevelopment",
        "discord",
        "discordptb",
        "discordcanary",
        "discorddevelopment",
        "discord-ptb",
        "discord-canary",
        "discord-development",
        "com.discordapp.Discord",
        "com.discordapp.DiscordPTB",
        "com.discordapp.DiscordCanary",
        "com.discordapp.DiscordDevelopment",
    ];
    let home = PathBuf::from(home);
    let dirs = [
        PathBuf::from("/usr/share"),
        PathBuf::from("/usr/lib64"),
        PathBuf::from("/usr/lib"),
        PathBuf::from("/opt"),
        home.join(".local/share"),
        home.join(".dvm"),
        PathBuf::from("/var/lib/flatpak/app"),
        home.join(".local/share/flatpak/app"),
    ];
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !NAMES.contains(&name.as_str()) {
                continue;
            }
            let mut p = e.path();
            let flatpak = name.starts_with("com.discordapp.");
            if flatpak {
                let short = name["com.discordapp.".len()..].to_ascii_lowercase();
                let short = if short == "discord" {
                    short
                } else {
                    format!("{}-{}", &short[..7], &short[7..])
                };
                p = p.join("current/active/files").join(short);
            }
            let res = p.join("resources");
            if is_valid_resources(&res) {
                push(&mut out, branch_label(&name), res, flatpak);
            }
        }
    }
    // the newer self-updating layout keeps app-* folders in the config dir
    for name in ["discord", "discordcanary", "discordptb"] {
        if let Some(res) = newest_app_resources(&home.join(".config").join(name)) {
            push(&mut out, branch_label(name), res, false);
        }
    }
    out
}

pub fn collect_classic_snapshot() -> Result<ClassicSnapshot> {
    let dist = classic_dist_dir()?;
    Ok(ClassicSnapshot {
        installs: find_installs(),
        has_build: dist.join("patcher.js").is_file(),
        dist_dir: dist.to_string_lossy().into_owned(),
    })
}

/// A minimal asar archive with `index.js` (requires our patcher) and `package.json`,
/// the same file the Vencord installer writes.
pub(super) fn build_app_asar(patcher: &Path) -> Vec<u8> {
    let index = format!(
        "require({})",
        serde_json::to_string(&patcher.to_string_lossy()).unwrap_or_default()
    );
    let pkg = "{\n\t\"name\": \"discord\",\n\t\"main\": \"index.js\"\n}";
    let header = serde_json::json!({
        "files": {
            "index.js": { "size": index.len(), "offset": "0" },
            "package.json": { "size": pkg.len(), "offset": index.len().to_string() }
        }
    })
    .to_string();
    let mut header = header.into_bytes();
    let aligned = (header.len() + 3) & !3;
    let pad = aligned - header.len();
    header.extend(std::iter::repeat_n(b'0', pad));
    let header_len = u32::try_from(header.len() - pad).unwrap_or(0);
    let aligned = u32::try_from(aligned).unwrap_or(0);

    let mut out = Vec::with_capacity(16 + header.len() + index.len() + pkg.len());
    out.extend(4u32.to_le_bytes());
    out.extend((aligned + 8).to_le_bytes());
    out.extend((aligned + 4).to_le_bytes());
    out.extend(header_len.to_le_bytes());
    out.extend(&header);
    out.extend(index.as_bytes());
    out.extend(pkg.as_bytes());
    out
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct Release {
    #[serde(default)]
    name: String,
    assets: Vec<Asset>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .user_agent(concat!(
            "RimalcordInstaller/",
            env!("CARGO_PKG_VERSION"),
            " (https://rimals.wtf)"
        ))
        .build()
}

/// Downloads the classic build into the rimalcord folder. Only ever from rimals.wtf.
pub fn download_classic_build() -> Result<String> {
    let a = agent();
    let rel: Release = a
        .get(CLASSIC_RELEASE_URL)
        .call()
        .context("Could not reach rimals.wtf")?
        .into_json()
        .context("rimals.wtf sent something unexpected")?;
    let dir = classic_dist_dir()?;
    fs::create_dir_all(&dir).with_context(|| format!("Could not create {}", dir.display()))?;
    // an empty package.json stops node from walking up into a package.json of the user's
    let _ = fs::write(dir.join("package.json"), "{}");
    for file in DIST_FILES {
        let asset = rel
            .assets
            .iter()
            .find(|x| x.name == file)
            .with_context(|| {
                format!("The classic build has no {file} yet. Try again in a few minutes.")
            })?;
        if !(asset.browser_download_url.starts_with("https://rimals.wtf/")
            || asset.browser_download_url.starts_with("https://www.rimals.wtf/"))
        {
            bail!("Refusing to download {file} from outside rimals.wtf");
        }
        let res = a
            .get(&asset.browser_download_url)
            .call()
            .with_context(|| format!("Could not download {file}"))?;
        let mut bytes = Vec::new();
        res.into_reader()
            .take(MAX_FILE_BYTES)
            .read_to_end(&mut bytes)?;
        if bytes.is_empty() {
            bail!("{file} came back empty");
        }
        let tmp = dir.join(format!("{file}.part"));
        fs::write(&tmp, &bytes)?;
        fs::rename(&tmp, dir.join(file))?;
    }
    Ok(if rel.name.is_empty() {
        "latest build".to_owned()
    } else {
        rel.name
    })
}

/// Closes Discord on Windows, where a running Discord keeps app.asar locked.
fn close_discord(resources: &Path) {
    #[cfg(target_os = "windows")]
    {
        let root = resources.parent().and_then(Path::parent);
        let exe = match root
            .and_then(|r| r.file_name())
            .map(|n| n.to_string_lossy().into_owned())
        {
            Some(n) if n.eq_ignore_ascii_case("DiscordPTB") => "DiscordPTB.exe",
            Some(n) if n.eq_ignore_ascii_case("DiscordCanary") => "DiscordCanary.exe",
            Some(n) if n.eq_ignore_ascii_case("DiscordDevelopment") => "DiscordDevelopment.exe",
            _ => "Discord.exe",
        };
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/IM", exe])
            .output();
        std::thread::sleep(Duration::from_millis(1200));
    }
    #[cfg(not(target_os = "windows"))]
    let _ = resources;
}

fn check_target(resources: &Path) -> Result<()> {
    if resources.file_name().is_none_or(|n| n != "resources") {
        bail!("Pick Discord's \"resources\" folder (the one with app.asar in it)");
    }
    if !is_valid_resources(resources) && !is_patched_resources(resources) {
        bail!(
            "No app.asar in {}. Is this really a Discord install?",
            resources.display()
        );
    }
    Ok(())
}

/// Installs (or repairs) rimalcord into a classic Discord.
pub fn install_classic(resources: &Path, is_flatpak: bool) -> Result<String> {
    check_target(resources)?;
    let build = download_classic_build()?;
    let patcher = classic_dist_dir()?.join("patcher.js");
    close_discord(resources);

    let app = resources.join("app.asar");
    let orig = resources.join("_app.asar");
    if !orig.exists() {
        fs::rename(&app, &orig)
            .context("Could not move Discord's app.asar. Close Discord and try again.")?;
    }
    let tmp = resources.join("app.asar.rimalcord");
    let written = fs::write(&tmp, build_app_asar(&patcher)).and_then(|()| {
        if app.is_dir() {
            fs::remove_dir_all(&app)?;
        }
        fs::rename(&tmp, &app)
    });
    if let Err(e) = written {
        // put the original back so Discord still starts
        let _ = fs::remove_file(&tmp);
        if !app.exists() {
            let _ = fs::rename(&orig, &app);
        }
        return Err(e).context("Could not write the new app.asar");
    }

    if is_flatpak {
        grant_flatpak(resources)?;
    }
    Ok(format!(
        "rimalcord ({build}) is installed in\n{}",
        resources.display()
    ))
}

/// Puts Discord's original app.asar back.
pub fn uninstall_classic(resources: &Path) -> Result<String> {
    check_target(resources)?;
    let orig = resources.join("_app.asar");
    if !orig.exists() {
        bail!("rimalcord is not installed in this Discord");
    }
    close_discord(resources);
    let app = resources.join("app.asar");
    let old = resources.join("app.asar.rimalcord-old");
    if app.exists() {
        fs::rename(&app, &old)
            .context("Could not remove rimalcord's app.asar. Close Discord and try again.")?;
    }
    if let Err(e) = fs::rename(&orig, &app) {
        let _ = fs::rename(&old, &app);
        return Err(e).context("Could not put Discord's app.asar back");
    }
    let _ = fs::remove_file(&old);
    Ok(format!(
        "Discord's original files are back in\n{}",
        resources.display()
    ))
}

/// Flatpak Discord can only read our folder after we allow it.
fn grant_flatpak(resources: &Path) -> Result<()> {
    let s = resources.to_string_lossy();
    let Some(id) = s.split('/').find(|p| p.starts_with("com.discordapp.")) else {
        return Ok(());
    };
    let dist = classic_dist_dir()?;
    let mut cmd = std::process::Command::new("flatpak");
    if !s.starts_with("/var") {
        cmd.arg("--user");
    }
    let ok = cmd
        .args(["override", id, &format!("--filesystem={}", dist.display())])
        .status()
        .map(|st| st.success())
        .unwrap_or(false);
    if !ok {
        bail!("Installed, but could not give the Discord Flatpak access to {}. Run: flatpak override --user {id} --filesystem={}", dist.display(), dist.display());
    }
    Ok(())
}
