# rimalcord

A Discord client mod for the normal Discord desktop app, from [rimals.wtf](https://rimals.wtf).

rimalcord is based on [Vencord](https://github.com/Vendicated/Vencord) by Vendicated and the Vencord contributors and
comes with the same plugins. Big thanks to them. Like Vencord, rimalcord is free software under the
[GPL-3.0](./LICENSE): you can read, change and share the code.

## Install

1. Download the rimalcord installer from the [installer releases](https://rimals.wtf/download)
   (`RimalcordInstaller.exe` on Windows, `RimalcordInstaller-linux` on Linux).
2. Close Discord, open the installer, pick your Discord and click **Install**.
3. Start Discord. rimalcord sits in the settings on the left.

If you had Vencord installed, uninstall it first with the Vencord installer.

rimalcord works with the classic Discord desktop app. Discord's new "Phoenix" app is not made of JavaScript, so no mod
can hook into it: switch it off under Settings → Phoenix.

## Build it yourself

```sh
pnpm install --frozen-lockfile
pnpm build --standalone
```

## Disclaimer

Client mods are against Discord's terms of service. People rarely get banned for them, but you use rimalcord at your
own risk. rimalcord is not made by, or connected to, Discord or the Vencord team.
