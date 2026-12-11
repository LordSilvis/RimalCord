//! PauseInvitesForever, PermissionFreeWill, ShowHiddenChannels, and ShowHiddenThings plugins.

use serde_json::{json, Value};

use crate::plugins::api::{
    HookCaps, NativePlugin, PluginContext, PluginSpec, SelectChoice, SettingDef, SettingKind,
};

use super::helpers::read_select_setting;

// ============================================================================
// 16. PauseInvitesForever
// ============================================================================

const PAUSE_INVITES_FOREVER_SPEC: PluginSpec = PluginSpec {
    id: "pauseInvitesForever",
    name: "PauseInvitesForever",
    description: "Brings back the option to pause invites indefinitely that stupit Discord removed.",
    authors: &["aerosstube"],
    tags: &["Servers"],
    required: false,
    hidden: false,
    requires_restart: true,
    default_enabled: false,
    dependencies: &[],
    capabilities: HookCaps::DYNAMIC_THEME,
    settings: &[],
};

/// Builds a Discord guild PATCH payload toggling the `INVITES_DISABLED` feature flag cleanly.
pub fn build_pause_invites_payload(existing_features: &[&str], pause: bool) -> Value {
    let mut features: Vec<String> = existing_features
        .iter()
        .map(|s| (*s).to_owned())
        .filter(|s| s != "INVITES_DISABLED")
        .collect();
    if pause {
        features.push("INVITES_DISABLED".to_owned());
    }
    json!({ "features": features })
}

pub(super) struct PauseInvitesForeverPlugin;

impl NativePlugin for PauseInvitesForeverPlugin {
    fn spec(&self) -> &'static PluginSpec {
        &PAUSE_INVITES_FOREVER_SPEC
    }

    fn dynamic_css(&self, _ctx: &PluginContext<'_>) -> Option<String> {
        Some(
            "/* Phencord: PauseInvitesForever */\n\
             :root { --phencord-pause-invites-forever: 1; }\n"
                .to_owned(),
        )
    }
}

// ============================================================================
// 17. PermissionFreeWill
// ============================================================================

const PERMISSION_FREE_WILL_SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "lockout",
        label: "Lockout",
        description: "Bypass the permission lockout prevention (\"Pretty sure you don't want to do this\")",
        kind: SettingKind::Bool { default: true },
        requires_restart: true,
    },
    SettingDef {
        key: "onboarding",
        label: "Onboarding",
        description: "Bypass the onboarding requirements (\"Making this change will make your server incompatible [...]\")",
        kind: SettingKind::Bool { default: true },
        requires_restart: true,
    },
];

const PERMISSION_FREE_WILL_SPEC: PluginSpec = PluginSpec {
    id: "permissionFreeWill",
    name: "PermissionFreeWill",
    description: "Disables the client-side restrictions for channel permission management.",
    authors: &["aerosstube"],
    tags: &["Servers", "Roles"],
    required: false,
    hidden: false,
    requires_restart: true,
    default_enabled: false,
    dependencies: &[],
    capabilities: HookCaps::DYNAMIC_THEME,
    settings: PERMISSION_FREE_WILL_SETTINGS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionEditorUiPolicy {
    pub suppress_lockout_prompt: bool,
    pub suppress_onboarding_prompt: bool,
}

/// Evaluates client-side UI prompt preferences for channel permission editing.
pub fn permission_editor_ui_policy(ctx: &PluginContext<'_>) -> PermissionEditorUiPolicy {
    PermissionEditorUiPolicy {
        suppress_lockout_prompt: ctx.bool("lockout"),
        suppress_onboarding_prompt: ctx.bool("onboarding"),
    }
}

pub(super) struct PermissionFreeWillPlugin;

impl NativePlugin for PermissionFreeWillPlugin {
    fn spec(&self) -> &'static PluginSpec {
        &PERMISSION_FREE_WILL_SPEC
    }

    fn dynamic_css(&self, ctx: &PluginContext<'_>) -> Option<String> {
        let policy = permission_editor_ui_policy(ctx);
        let lockout = usize::from(policy.suppress_lockout_prompt);
        let onboarding = usize::from(policy.suppress_onboarding_prompt);
        Some(format!(
            "/* Phencord: PermissionFreeWill (lockout={lockout}, onboarding={onboarding}) */\n\
             :root {{\n\
               --phencord-perm-freewill-lockout: {lockout};\n\
               --phencord-perm-freewill-onboarding: {onboarding};\n\
             }}\n"
        ))
    }
}

// ============================================================================
// 21. ShowHiddenChannels
// ============================================================================

const CHANNEL_FILTER_OPTIONS: &[SelectChoice] = &[
    SelectChoice {
        label: "All hidden channels",
        value: "0",
    },
    SelectChoice {
        label: "Only voice and stage channels",
        value: "1",
    },
    SelectChoice {
        label: "Only voice and stage channels with users connected",
        value: "2",
    },
];

const SHOW_MODE_OPTIONS: &[SelectChoice] = &[
    SelectChoice {
        label: "Plain style with Lock Icon instead",
        value: "0",
    },
    SelectChoice {
        label: "Muted style with hidden eye icon on the right",
        value: "1",
    },
];

const SHOW_HIDDEN_CHANNELS_SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "channelFilter",
        label: "Channel Filter",
        description: "Which hidden channels to show. Other hidden channels only show their name and topic if Discord didn't hide them, but in voice channels you can still see who's connected.",
        kind: SettingKind::Select {
            default: "0",
            options: CHANNEL_FILTER_OPTIONS,
        },
        requires_restart: true,
    },
    SettingDef {
        key: "showMode",
        label: "Show Mode",
        description: "The mode used to display hidden channels.",
        kind: SettingKind::Select {
            default: "0",
            options: SHOW_MODE_OPTIONS,
        },
        requires_restart: true,
    },
];

const SHOW_HIDDEN_CHANNELS_SPEC: PluginSpec = PluginSpec {
    id: "showHiddenChannels",
    name: "ShowHiddenChannels",
    description: "Shows hidden channels. Discord heavily limited this functionality. More info in the plugin settings.",
    authors: &["aerosstube"],
    tags: &["Servers", "Utility"],
    required: false,
    hidden: false,
    requires_restart: true,
    default_enabled: false,
    dependencies: &[],
    // rimalcord: on Phoenix this works on the gateway data, not on CSS
    capabilities: HookCaps(HookCaps::DYNAMIC_THEME.0 | HookCaps::GATEWAY.0),
    settings: SHOW_HIDDEN_CHANNELS_SETTINGS,
};

/// Evaluates whether a locked/hidden channel should be displayed in the channel sidebar
/// according to `channelFilter` (Discord channel types: 2 = GuildVoice, 13 = GuildStageVoice).
pub fn should_show_hidden_channel(
    channel_type: u8,
    connected_users: usize,
    ctx: &PluginContext<'_>,
) -> bool {
    let is_voice_or_stage = matches!(channel_type, 2 | 13);
    match read_select_setting(ctx, "channelFilter", "0").trim() {
        "1" => is_voice_or_stage,
        "2" => is_voice_or_stage && connected_users > 0,
        _ => true,
    }
}

pub(super) struct ShowHiddenChannelsPlugin;

/// VIEW_CHANNEL permission bit
const VIEW_CHANNEL: u64 = 1 << 10;

/// Takes VIEW_CHANNEL out of every "deny" of this channel. Returns true if anything changed.
pub fn unhide_channel(ch: &mut Value, ctx: &PluginContext<'_>) -> bool {
    let kind = ch.get("type").and_then(Value::as_u64).unwrap_or(0);
    if !should_show_hidden_channel(u8::try_from(kind).unwrap_or(0), 1, ctx) {
        return false;
    }
    let Some(list) = ch.get_mut("permission_overwrites").and_then(Value::as_array_mut) else {
        return false;
    };
    let mut changed = false;
    for ow in list {
        let Some(deny) = ow.get_mut("deny") else { continue };
        let bits = match deny {
            Value::String(s) => s.parse::<u64>().ok(),
            Value::Number(n) => n.as_u64(),
            _ => None,
        };
        if let Some(bits) = bits.filter(|b| b & VIEW_CHANNEL != 0) {
            let new = bits & !VIEW_CHANNEL;
            *deny = if deny.is_string() { Value::String(new.to_string()) } else { json!(new) };
            changed = true;
        }
    }
    changed
}

fn unhide_list(list: Option<&mut Value>, ctx: &PluginContext<'_>) -> bool {
    let mut changed = false;
    if let Some(arr) = list.and_then(Value::as_array_mut) {
        for ch in arr {
            changed |= unhide_channel(ch, ctx);
        }
    }
    changed
}

impl NativePlugin for ShowHiddenChannelsPlugin {
    fn spec(&self) -> &'static PluginSpec {
        &SHOW_HIDDEN_CHANNELS_SPEC
    }

    fn rewrites_gateway_event(&self, event: &str) -> bool {
        matches!(event, "READY" | "GUILD_CREATE" | "CHANNEL_CREATE" | "CHANNEL_UPDATE")
    }

    /// Discord hides a channel when an overwrite denies VIEW_CHANNEL. Dropping that deny from
    /// the data Discord receives makes the channel show up (its messages stay locked server-side).
    fn rewrite_gateway_event(
        &self,
        event: &str,
        data: &Value,
        ctx: &PluginContext<'_>,
    ) -> Option<(&'static str, Value)> {
        let mut v = data.clone();
        let (name, changed) = match event {
            "READY" => {
                let mut changed = false;
                if let Some(guilds) = v.get_mut("guilds").and_then(Value::as_array_mut) {
                    for g in guilds {
                        changed |= unhide_list(g.get_mut("channels"), ctx);
                    }
                }
                ("READY", changed)
            }
            "GUILD_CREATE" => {
                let changed = unhide_list(v.get_mut("channels"), ctx);
                ("GUILD_CREATE", changed)
            }
            "CHANNEL_CREATE" => ("CHANNEL_CREATE", unhide_channel(&mut v, ctx)),
            "CHANNEL_UPDATE" => ("CHANNEL_UPDATE", unhide_channel(&mut v, ctx)),
            _ => return None,
        };
        changed.then_some((name, v))
    }

    fn dynamic_css(&self, ctx: &PluginContext<'_>) -> Option<String> {
        let mode = read_select_setting(ctx, "showMode", "0");
        let filter = match read_select_setting(ctx, "channelFilter", "0").trim() {
            "1" => "1",
            "2" => "2",
            _ => "0",
        };
        if mode.trim() == "1" {
            Some(format!(
                "/* Phencord: ShowHiddenChannels (mode=muted, filter={filter}) */\n\
                 :root {{ --phencord-shc-filter: {filter}; --phencord-shc-mode: 1; }}\n\
                 .phencord-hidden-channel {{ opacity: 0.55; }}\n"
            ))
        } else {
            Some(format!(
                "/* Phencord: ShowHiddenChannels (mode=lock, filter={filter}) */\n\
                 :root {{ --phencord-shc-filter: {filter}; --phencord-shc-mode: 0; }}\n\
                 .phencord-hidden-channel {{ opacity: 1; }}\n"
            ))
        }
    }
}

// ============================================================================
// 22. ShowHiddenThings
// ============================================================================

const SHOW_HIDDEN_THINGS_SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "showTimeouts",
        label: "Show Timeouts",
        description: "Show member timeout icons in chat.",
        kind: SettingKind::Bool { default: true },
        requires_restart: true,
    },
    SettingDef {
        key: "showInvitesPaused",
        label: "Show Invites Paused",
        description: "Show the invites paused tooltip in the server list.",
        kind: SettingKind::Bool { default: true },
        requires_restart: true,
    },
    SettingDef {
        key: "showModView",
        label: "Show Mod View",
        description: "Show the member mod view context menu item in all servers.",
        kind: SettingKind::Bool { default: true },
        requires_restart: true,
    },
];

const SHOW_HIDDEN_THINGS_SPEC: PluginSpec = PluginSpec {
    id: "showHiddenThings",
    name: "ShowHiddenThings",
    description: "Displays various hidden & moderator-only things regardless of permissions.",
    authors: &["aerosstube"],
    tags: &["Servers", "Utility"],
    required: false,
    hidden: false,
    requires_restart: true,
    default_enabled: false,
    dependencies: &[],
    capabilities: HookCaps::DYNAMIC_THEME,
    settings: SHOW_HIDDEN_THINGS_SETTINGS,
};

pub(super) struct ShowHiddenThingsPlugin;

impl NativePlugin for ShowHiddenThingsPlugin {
    fn spec(&self) -> &'static PluginSpec {
        &SHOW_HIDDEN_THINGS_SPEC
    }

    fn dynamic_css(&self, ctx: &PluginContext<'_>) -> Option<String> {
        let timeouts = usize::from(ctx.bool("showTimeouts"));
        let invites = usize::from(ctx.bool("showInvitesPaused"));
        let mod_view = usize::from(ctx.bool("showModView"));
        Some(format!(
            "/* Phencord: ShowHiddenThings */\n\
             :root {{\n\
               --phencord-show-timeouts: {timeouts};\n\
               --phencord-show-invites-paused: {invites};\n\
               --phencord-show-mod-view: {mod_view};\n\
             }}\n"
        ))
    }
}

#[cfg(test)]
mod rimalcord_tests {
    use super::*;
    use phencord_common::PhencordConfig;

    #[test]
    fn show_hidden_channels_drops_view_channel_denies() {
        let p = ShowHiddenChannelsPlugin;
        let cfg = PhencordConfig::default();
        let ctx = PluginContext::new(p.spec(), &cfg);
        let guild = json!({ "id": "1", "channels": [
            { "id": "10", "type": 0, "permission_overwrites": [
                { "id": "1", "type": 0, "allow": "0", "deny": "1024" },
                { "id": "5", "type": 0, "allow": "0", "deny": "3072" } ] },
            { "id": "11", "type": 0, "permission_overwrites": [ { "id": "1", "type": 0, "allow": "0", "deny": "2048" } ] }
        ]});
        let (ev, out) = p.rewrite_gateway_event("GUILD_CREATE", &guild, &ctx).expect("changed");
        assert_eq!(ev, "GUILD_CREATE");
        assert_eq!(out["channels"][0]["permission_overwrites"][0]["deny"], "0");
        assert_eq!(out["channels"][0]["permission_overwrites"][1]["deny"], "2048");
        assert_eq!(out["channels"][1]["permission_overwrites"][0]["deny"], "2048");
        // nothing hidden: leave the event alone
        let open = json!({ "id": "12", "type": 0, "permission_overwrites": [] });
        assert!(p.rewrite_gateway_event("CHANNEL_UPDATE", &open, &ctx).is_none());
        let ready = json!({ "guilds": [guild] });
        let (_, r) = p.rewrite_gateway_event("READY", &ready, &ctx).expect("changed");
        assert_eq!(r["guilds"][0]["channels"][0]["permission_overwrites"][0]["deny"], "0");
    }
}
