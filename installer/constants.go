/*
 * SPDX-License-Identifier: GPL-3.0
 * Vencord Installer, a cross platform gui/cli app for installing Vencord
 * Copyright (c) 2023 Vendicated and Vencord contributors
 */

package main

import (
	"vencordinstaller/buildinfo"
)

const ReleaseUrl = "https://rimals.wtf/api/rimalcord/releases/tags/devbuild"

// same url on purpose: never fall back to anything outside your own releases
const ReleaseUrlFallback = ReleaseUrl
const InstallerReleaseUrl = "https://rimals.wtf/api/rimalcord/releases/tags/installer"
const InstallerReleaseUrlFallback = InstallerReleaseUrl

var UserAgent = "RimalcordInstaller/" + buildinfo.InstallerGitHash + " (https://rimals.wtf)"

var LinuxDiscordNames = []string{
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
	// Flatpak
	"com.discordapp.Discord",
	"com.discordapp.DiscordPTB",
	"com.discordapp.DiscordCanary",
	"com.discordapp.DiscordDevelopment",
}
