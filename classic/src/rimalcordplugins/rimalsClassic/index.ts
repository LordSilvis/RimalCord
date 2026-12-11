/*
 * rimalcord, a Discord client mod
 * Copyright (c) 2026 Rimals
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { definePluginSettings } from "@api/Settings";
import { disableStyle, enableStyle } from "@api/Styles";
import { Devs } from "@utils/constants";
import definePlugin, { OptionType } from "@utils/types";

import discordStyle from "./discord.css?managed";
import settingsStyle from "./settings.css?managed";

const settings = definePluginSettings({
    wholeDiscord: {
        type: OptionType.BOOLEAN,
        description: "Put all of Discord in the Classic 2016 look too (light grey, white, Rimals blue, the old font)",
        default: false,
        onChange: on => (on ? enableStyle(discordStyle) : disableStyle(discordStyle))
    }
});

export default definePlugin({
    name: "RimalsClassic",
    description: "Gives rimalcord's settings the old Rimals website look: the old font, square corners, blue lines and green buttons. Can do all of Discord too.",
    tags: ["Appearance", "Customisation"],
    authors: [Devs.Rimals],
    enabledByDefault: true,
    settings,
    managedStyle: settingsStyle,
    start() {
        if (settings.store.wholeDiscord) enableStyle(discordStyle);
    },
    stop() {
        disableStyle(discordStyle);
    }
});
