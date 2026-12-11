//! Hot-path message & gateway event dispatchers over active native plugins.

use std::sync::Arc;

use super::api::{self, PluginContext};
use super::lifecycle::STATE;
use super::registry::REGISTRY;

/// rimalcord: logs which plugin changed which kind of message, a limited number of times,
/// so a log shows which plugins really do something.
fn note_change(kind: &str, plugin: &str) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    if N.fetch_add(1, Ordering::Relaxed) < 60 {
        log::info!("plugins: {plugin} changed an {kind} message");
    }
}

/// Dispatches an outgoing Discord message JSON object through every currently active subscriber.
pub fn dispatch_outgoing_message(msg: &mut serde_json::Value) -> bool {
    let (indices, cfg) = {
        let Ok(st) = STATE.read() else {
            return false;
        };
        if st.active_outgoing.is_empty() {
            return false;
        }
        (st.active_outgoing.clone(), Arc::clone(&st.last_config))
    };
    let mut modified = false;
    for idx in indices {
        let p = &REGISTRY.plugins[idx];
        let ctx = PluginContext::new(p.spec(), &cfg);
        if p.on_outgoing_message(msg, &ctx) {
            note_change("outgoing", p.spec().name);
            modified = true;
        }
    }
    modified
}

/// Dispatches an edited Discord message string through every currently active subscriber.
pub fn dispatch_edit_message(content: &mut String) -> bool {
    let (indices, cfg) = {
        let Ok(st) = STATE.read() else {
            return false;
        };
        if st.active_edit.is_empty() {
            return false;
        }
        (st.active_edit.clone(), Arc::clone(&st.last_config))
    };
    let mut modified = false;
    for idx in indices {
        let p = &REGISTRY.plugins[idx];
        let ctx = PluginContext::new(p.spec(), &cfg);
        if p.on_edit_message(content, &ctx) {
            note_change("edited", p.spec().name);
            modified = true;
        }
    }
    modified
}

/// Dispatches an incoming Discord `Message` JSON object through every currently active subscriber.
pub fn dispatch_incoming_message(msg: &mut serde_json::Value) -> bool {
    let (indices, cfg) = {
        let Ok(st) = STATE.read() else {
            return false;
        };
        if st.active_incoming.is_empty() {
            return false;
        }
        (st.active_incoming.clone(), Arc::clone(&st.last_config))
    };
    let mut modified = false;
    for idx in indices {
        let p = &REGISTRY.plugins[idx];
        let ctx = PluginContext::new(p.spec(), &cfg);
        if p.on_incoming_message(msg, &ctx) {
            note_change("incoming", p.spec().name);
            modified = true;
        }
    }
    modified
}

/// Dispatches a live Discord Gateway event through every currently active `HookCaps::GATEWAY` subscriber.
/// True if an active gateway plugin wants to rewrite this event.
pub fn wants_gateway_rewrite(event: &str) -> bool {
    let Ok(st) = STATE.read() else { return false };
    st.active_gateway
        .iter()
        .any(|&idx| REGISTRY.plugins[idx].rewrites_gateway_event(event))
}

/// Asks the active gateway plugins whether an event should be swapped before Discord sees it.
pub fn rewrite_gateway_event(
    event: &str,
    data: &serde_json::Value,
) -> Option<(&'static str, serde_json::Value)> {
    let (indices, cfg) = {
        let st = STATE.read().ok()?;
        if st.active_gateway.is_empty() {
            return None;
        }
        (st.active_gateway.clone(), Arc::clone(&st.last_config))
    };
    indices.into_iter().find_map(|idx| {
        let p = &REGISTRY.plugins[idx];
        let ctx = PluginContext::new(p.spec(), &cfg);
        p.rewrite_gateway_event(event, data, &ctx)
    })
}

pub fn dispatch_gateway_event(event: &str, data: &serde_json::Value) {
    if event == "READY" {
        if let Some(uid) = data
            .get("user")
            .and_then(|u| u.get("id"))
            .and_then(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .or_else(|| v.as_u64().map(|n| n.to_string()))
            })
        {
            api::set_current_user_id(&uid);
        }
    }
    let (indices, cfg) = {
        let Ok(st) = STATE.read() else {
            return;
        };
        if st.active_gateway.is_empty() {
            return;
        }
        (st.active_gateway.clone(), Arc::clone(&st.last_config))
    };
    for idx in indices {
        let p = &REGISTRY.plugins[idx];
        let ctx = PluginContext::new(p.spec(), &cfg);
        p.on_gateway_event(event, data, &ctx);
    }
}
