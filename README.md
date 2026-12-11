# rimalcord

Your own Vencord, for Discord Phoenix and classic Discord. Website: [rimals.wtf](https://rimals.wtf)

| Folder | What it is | For |
|---|---|---|
| `phoenix/` | rimalcord for the new Discord Phoenix app (mod + installer), own plugins in `phoenix/plugins/rimals` | Discord Phoenix |
| `classic/` | rimalcord mod: Vencord + Equicord's extra plugins + our own (`src/rimalcordplugins`) | classic Discord (Phoenix off) |
| `installer/` | installer for the classic mod | classic Discord |

This repo is private. GitHub Actions builds everything and puts it into this repo's releases.
rimals.wtf reads those releases with a token and hands them out, so the installers and updaters
only ever talk to rimals.wtf.

## Releasing

| What | How | Release |
|---|---|---|
| Phoenix | push a tag like `v1.0.2` | `v1.0.2` (latest) |
| Classic mod | push to `main` with changes in `classic/` | `devbuild` |
| Classic installer | push a tag like `installer-v1.0.1` | `installer` |

## rimals.wtf

The site lives in the eywa.lol project (`app/rimalcord`). It needs `RIMALCORD_GITHUB_TOKEN` on Vercel:
a fine-grained token with read access to this repo's Contents.

## Credits

- `classic/` and `installer/` are based on [Vencord](https://github.com/Vendicated/Vencord) and its [Installer](https://github.com/Vencord/Installer) (GPL-3.0). `classic/src/equicordplugins` comes from [Equicord](https://github.com/Equicord/Equicord) (GPL-3.0).
- `phoenix/` is based on [Phencord](https://github.com/aerosstube/phencord) (MIT).

Client mods are against Discord's Terms of Service. Use at your own risk.
