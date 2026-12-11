<p align="center">
  <img src="assets/phencord-128.png" width="112" height="112" alt="rimalcord" />
</p>

<h1 align="center">rimalcord for Phoenix</h1>

<p align="center">Your Vencord-style mod for the new Discord Phoenix desktop client.</p>

## What it is

Discord Phoenix is Discord's new desktop app, written in Rust. Classic mods like Vencord can't load into it.
rimalcord for Phoenix hooks into the native app instead and brings the Vencord experience there:
plugins, themes, QuickCSS and its own settings tab inside Discord.

For the classic Discord client see the classic folder.

## Install

### Windows
Download `RimalcordPhoenixInstaller-windows-x86_64.exe` from [rimals.wtf/download](https://rimals.wtf/download) and open it.

### Linux
Download `RimalcordPhoenixInstaller-linux-x86_64` from [rimals.wtf/download](https://rimals.wtf/download), then:

```sh
chmod +x RimalcordPhoenixInstaller-linux-x86_64
./RimalcordPhoenixInstaller-linux-x86_64
```

In the installer, pick your Discord Phoenix install and click **Install**. Then open Discord, the **rimalcord** section is in User Settings.

## Releasing

Push a tag like `v1.0.1` and GitHub Actions builds the installers and publishes the release. The built-in updater picks it up.

## Credits

Based on [Phencord](https://github.com/aerosstube/phencord) by aerosstube (MIT). Plugins follow [Vencord](https://github.com/Vendicated/Vencord) by Vendicated and contributors.

## Disclaimer

Client mods are against Discord's Terms of Service. Use at your own risk.
