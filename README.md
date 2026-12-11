<div align="center">

<img src=".github/assets/banner.jpg" alt="rimalcord" width="100%" />

<br />

**Your own Vencord. For the new Discord Phoenix and for classic Discord.**

317 plugins · 35 themes · QuickCSS · updates itself · Windows & Linux

[**Download**](https://rimals.wtf/download) · [Plugins](https://rimals.wtf/plugins) · [Themes](https://rimals.wtf/themes) · [Install guide](https://rimals.wtf/install) · [Updates](https://rimals.wtf/updates)

</div>

---

> [!WARNING]
> **rimalcord is not made by, endorsed by or associated with Discord.** Client mods are not allowed by Discord's Terms of Service. Use rimalcord at your own risk.

## What is rimalcord?

rimalcord is a client mod for the Discord desktop app, made by Rimals. It adds a **rimalcord** section to Discord's settings with plugins, themes, QuickCSS, an updater and backups.

It comes in two versions:

| | Phoenix | Classic |
|---|---|---|
| For | Discord's new Rust app | the old app (Phoenix off) |
| Plugins | 163 | 317 (Vencord + Equicord + ours) |
| Our own plugins | ✅ | ✅ |
| Themes & QuickCSS | ✅ | ✅ |
| Updates itself | ✅ | ✅ |
| Windows & Linux | ✅ | ✅ |

<div align="center">
<img src=".github/assets/settings.png" alt="rimalcord settings in Discord" width="88%" />
<br /><sub>The rimalcord section in Discord's settings</sub>
</div>

## Our own plugins

| Plugin | Command | What it does |
|---|---|---|
| **RobloxLookup** | `/roblox user` | Looks up any Roblox player: name, ID, join date, friends, followers, avatar |
| **Timestamps** | `/timestamp when` | Times that show in everyone's own time zone, all 7 Discord styles |
| **Calculator** | `/calc sum` | Works out sums: `+ - * / % ^`, brackets, `sqrt`, `sin`, `log`, `pi` |

<div align="center">
<img src=".github/assets/timestamps.png" alt="Timestamps preview" width="44%" />
&nbsp;
<img src=".github/assets/plugins.png" alt="Plugins tab" width="44%" />
</div>

On classic they're slash commands only you see. On Phoenix you send the command and rimalcord swaps it for the answer before it goes out.

## Themes

35 themes of our own, dark and light, from **Classic 2016** to **Synthwave**. Every one works on both versions, and any BetterDiscord or Vencord `.theme.css` works too.

<div align="center">
<img src=".github/assets/themes.png" alt="Classic 2016 theme" width="88%" />
</div>

## Install

1. Get the installer from **[rimals.wtf/download](https://rimals.wtf/download)**, the only official place.
2. Open it, pick the **Discord Phoenix** or **Classic Discord** tab, choose your Discord and press **Install**. One installer for both.
3. Restart Discord. rimalcord is in User Settings.

Coming from Vencord? Export your settings there first and uninstall it. Full guide: [rimals.wtf/install](https://rimals.wtf/install).

## This repo

| Folder | What's inside |
|---|---|
| `phoenix/` | rimalcord for Discord Phoenix (Rust) and **our own installer** for Phoenix and classic. Our plugins: `phoenix/plugins/rimals` |
| `classic/` | rimalcord for classic Discord: Vencord + `src/equicordplugins` + our own `src/rimalcordplugins` |
| `.github/workflows/` | builds everything and publishes the releases |

The repo is private. GitHub Actions builds everything into this repo's releases, and rimals.wtf hands the files out, so installers and updaters only ever talk to rimals.wtf.

### Releasing

| What | How | Release |
|---|---|---|
| Phoenix + the installer | raise `version` in `phoenix/Cargo.toml`, then push the same tag (e.g. `v1.0.3`) | `v1.0.3` (latest) |
| Classic mod | push to `main` with changes in `classic/` | `devbuild` |

Needs **Settings › Actions › General › Workflow permissions: Read and write**. rimals.wtf needs `RIMALCORD_GITHUB_TOKEN` (read-only, this repo).

## Credits

rimalcord stands on the shoulders of:

- [Vencord](https://github.com/Vendicated/Vencord) (GPL-3.0)
- [Equicord](https://github.com/Equicord/Equicord) (GPL-3.0)
- [Phencord](https://github.com/aerosstube/phencord) (MIT)

Thanks to every plugin author. The full list is on [rimals.wtf/credits](https://rimals.wtf/credits).

<div align="center">
<br />
<img src=".github/assets/icon.png" alt="" width="48" />
<br />
<sub>Made by Rimals · <a href="https://rimals.wtf">rimals.wtf</a></sub>
</div>
