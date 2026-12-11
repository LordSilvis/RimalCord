//! IPC for the "Classic Discord" tab of the installer.
use std::path::PathBuf;

use serde::Deserialize;
use tao::event_loop::EventLoopProxy;

use crate::ipc::InFlightGuard;
use crate::{actions, UiEvent};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
#[allow(clippy::enum_variant_names)] // the names are the ipc action names ("classic_install", ...)
pub(crate) enum ClassicCommand {
    ClassicInit,
    ClassicInstall { path: String, flatpak: bool },
    ClassicUninstall { path: String },
    RemoveEverything,
    /// rimalcord: the new Phoenix engine (Sunbird based)
    EngineInstall,
    EngineUninstall,
}

fn push(proxy: &EventLoopProxy<UiEvent>, payload: serde_json::Value) {
    let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned());
    let _ = proxy.send_event(UiEvent::EvalJson(json));
}

fn snapshot(proxy: &EventLoopProxy<UiEvent>) {
    match actions::collect_classic_snapshot() {
        Ok(s) => push(
            proxy,
            serde_json::json!({ "type": "classic_snapshot", "data": s }),
        ),
        Err(e) => push(
            proxy,
            serde_json::json!({ "type": "modal_error", "title": "Oh No :(", "message": e.to_string() }),
        ),
    }
}

/// Returns true when `raw` was a classic command (handled here).
pub(crate) fn try_handle(raw: &str, proxy: &EventLoopProxy<UiEvent>) -> bool {
    let Ok(cmd) = serde_json::from_str::<ClassicCommand>(raw) else {
        return false;
    };
    let guard = match cmd {
        ClassicCommand::ClassicInit => None,
        _ => match InFlightGuard::try_acquire() {
            Some(g) => Some(g),
            None => return true,
        },
    };
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        let _guard = guard;
        match cmd {
            ClassicCommand::ClassicInit => {
                push(&proxy, serde_json::json!({ "type": "engine_state", "installed": actions::engine_installed() }));
                snapshot(&proxy)
            }
            ClassicCommand::ClassicInstall { path, flatpak } => {
                push(
                    &proxy,
                    serde_json::json!({ "type": "busy", "label": "Downloading rimalcord from rimals.wtf and installing..." }),
                );
                let res = actions::install_classic(&PathBuf::from(&path), flatpak);
                snapshot(&proxy);
                match res {
                    Ok(msg) => push(
                        &proxy,
                        serde_json::json!({
                            "type": "modal_success", "title": "Installed!",
                            "message": "rimalcord is installed. Open Discord and look for the rimalcord section in User Settings.",
                            "extra": msg
                        }),
                    ),
                    Err(e) => push(
                        &proxy,
                        serde_json::json!({ "type": "modal_error", "title": "Install Failed", "message": format!("{e:#}") }),
                    ),
                }
            }
            ClassicCommand::RemoveEverything => {
                push(
                    &proxy,
                    serde_json::json!({ "type": "busy", "label": "Removing rimalcord and all of its data..." }),
                );
                let res = actions::remove_everything();
                snapshot(&proxy);
                if let Ok(s) = actions::collect_snapshot() {
                    push(&proxy, serde_json::json!({ "type": "snapshot", "data": s }));
                }
                match res {
                    Ok(msg) => {
                        // be honest when something could not be deleted
                        let (title, text) = if msg.contains("Could not") {
                            ("Almost gone", "rimalcord is out of Discord, but some files could not be deleted. Restart your PC and press Remove everything again.")
                        } else if msg.contains("as soon as you close") {
                            ("All gone", "rimalcord is removed. The last files are deleted once you close this installer.")
                        } else {
                            ("All gone", "rimalcord and all of its data are removed. You can delete this installer now.")
                        };
                        push(
                            &proxy,
                            serde_json::json!({ "type": "modal_success", "title": title, "message": text, "extra": msg }),
                        );
                    }
                    Err(e) => push(
                        &proxy,
                        serde_json::json!({ "type": "modal_error", "title": "Remove Failed", "message": format!("{e:#}") }),
                    ),
                }
            }
            ClassicCommand::EngineInstall | ClassicCommand::EngineUninstall => {
                let install = matches!(cmd, ClassicCommand::EngineInstall);
                push(
                    &proxy,
                    serde_json::json!({ "type": "busy", "label": if install { "Downloading the new engine from rimals.wtf..." } else { "Removing the new engine..." } }),
                );
                let res = if install { actions::install_engine() } else { actions::uninstall_engine() };
                push(&proxy, serde_json::json!({ "type": "engine_state", "installed": actions::engine_installed() }));
                match res {
                    Ok(msg) => push(
                        &proxy,
                        serde_json::json!({ "type": "modal_success", "title": if install { "On its way!" } else { "Removed" }, "message": msg }),
                    ),
                    Err(e) => push(
                        &proxy,
                        serde_json::json!({ "type": "modal_error", "title": "New engine", "message": format!("{e:#}") }),
                    ),
                }
            }
            ClassicCommand::ClassicUninstall { path } => {
                push(
                    &proxy,
                    serde_json::json!({ "type": "busy", "label": "Uninstalling rimalcord..." }),
                );
                let res = actions::uninstall_classic(&PathBuf::from(&path));
                snapshot(&proxy);
                match res {
                    Ok(msg) => push(
                        &proxy,
                        serde_json::json!({
                            "type": "modal_success", "title": "Uninstalled",
                            "message": "rimalcord has been removed from this Discord.", "extra": msg
                        }),
                    ),
                    Err(e) => push(
                        &proxy,
                        serde_json::json!({ "type": "modal_error", "title": "Uninstall Failed", "message": format!("{e:#}") }),
                    ),
                }
            }
        }
    });
    true
}
