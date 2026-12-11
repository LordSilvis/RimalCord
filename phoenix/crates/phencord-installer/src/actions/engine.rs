//! rimalcord: the new Phoenix engine (built on Sunbird). The installer fetches its launcher from
//! rimals.wtf and runs it once; the launcher installs itself into %LOCALAPPDATA%\RimalCord,
//! adds the Start Menu entry and starts Discord with it.

use anyhow::{bail, Result};
#[cfg(target_os = "windows")]
use anyhow::Context;

#[cfg(target_os = "windows")]
fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    }
}

/// %LOCALAPPDATA%\RimalCord\sunbird.exe, the installed launcher of the new engine.
#[cfg(target_os = "windows")]
fn installed_launcher() -> Option<std::path::PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?;
    let exe = std::path::PathBuf::from(local).join("RimalCord").join("sunbird.exe");
    exe.is_file().then_some(exe)
}

pub fn engine_installed() -> bool {
    #[cfg(target_os = "windows")]
    {
        installed_launcher().is_some()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[cfg(target_os = "windows")]
pub fn install_engine() -> Result<String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;

    let url = format!("https://www.rimals.wtf/api/rimalcord/sb/RimalCord-Phoenix-windows-{}.exe", arch());
    let res = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(240))
        .user_agent(concat!("RimalcordInstaller/", env!("CARGO_PKG_VERSION"), " (https://rimals.wtf)"))
        .build()
        .get(&url)
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => anyhow::anyhow!(
                "There is no build of the new engine on rimals.wtf yet. It appears once the sb-v* release on GitHub has finished building."
            ),
            other => anyhow::anyhow!("Could not download the new engine from rimals.wtf: {other}"),
        })?;
    let mut bytes = Vec::new();
    res.into_reader().take(64 << 20).read_to_end(&mut bytes)?;
    if bytes.len() < 1024 || &bytes[..2] != b"MZ" {
        bail!("rimals.wtf sent something that isn't a Windows program, so it wasn't started.");
    }
    // saved into RimalCord's own folder, not Temp: a program that drops an exe into Temp and starts it is
    // exactly what virus scanners look for
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("RimalCord");
    std::fs::create_dir_all(&dir).with_context(|| format!("Could not create {}", dir.display()))?;
    let path = dir.join("RimalCord-Phoenix-setup.exe");
    std::fs::write(&path, &bytes).with_context(|| format!("Could not save {}", path.display()))?;
    std::process::Command::new(&path)
        .creation_flags(0x0000_0008) // detached: it keeps running after the installer closes
        .spawn()
        .context("Could not start the new engine's setup")?;
    Ok("The new engine is installing itself. Discord starts with it in a moment, and \"RimalCord\" is in your Start Menu from now on.".to_owned())
}

#[cfg(not(target_os = "windows"))]
pub fn install_engine() -> Result<String> {
    bail!("The new engine is Windows-only for now. On Linux, use the normal Install button.")
}

#[cfg(target_os = "windows")]
pub fn uninstall_engine() -> Result<String> {
    let exe = installed_launcher().context("The new engine isn't installed.")?;
    let status = std::process::Command::new(&exe)
        .arg("--uninstall")
        .status()
        .context("Could not start the new engine's uninstaller")?;
    if !status.success() {
        bail!("The new engine's uninstaller stopped with an error ({status}).");
    }
    Ok("The new engine is removed. Discord itself was not changed.".to_owned())
}

#[cfg(not(target_os = "windows"))]
pub fn uninstall_engine() -> Result<String> {
    bail!("The new engine is Windows-only for now.")
}
