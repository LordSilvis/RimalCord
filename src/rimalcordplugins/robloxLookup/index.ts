/*
 * rimalcord, a Discord client mod
 * Copyright (c) 2026 Rimals
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { ApplicationCommandInputType, ApplicationCommandOptionType, findOption, sendBotMessage } from "@api/Commands";
import { Devs } from "@utils/constants";
import definePlugin, { PluginNative } from "@utils/types";

const Native = VencordNative.pluginHelpers.RobloxLookup as PluginNative<typeof import("./native")>;

const n = (v: number | null) => (v == null ? "?" : v.toLocaleString());

export default definePlugin({
    name: "RobloxLookup",
    description: "Look up any Roblox player with /roblox: name, display name, join date, friends, followers and their avatar. Only you see the answer.",
    tags: ["Commands", "Utility"],
    authors: [Devs.Rimals],
    commands: [
        {
            name: "roblox",
            description: "Look up a Roblox player by username or user id",
            inputType: ApplicationCommandInputType.BUILT_IN,
            options: [
                {
                    name: "user",
                    description: "Username or user id",
                    type: ApplicationCommandOptionType.STRING,
                    required: true
                }
            ],
            execute: async (args, ctx) => {
                const query = findOption<string>(args, "user", "");
                let user: Awaited<ReturnType<typeof Native.lookup>> = null;
                try {
                    user = await Native.lookup(query);
                } catch (e) {
                    sendBotMessage(ctx.channel.id, { content: `Couldn't reach Roblox right now (${(e as Error).message}).` });
                    return;
                }
                if (!user) {
                    sendBotMessage(ctx.channel.id, { content: `No Roblox player called **${query}**.` });
                    return;
                }
                const created = Math.round(new Date(user.created).getTime() / 1000);
                sendBotMessage(ctx.channel.id, {
                    embeds: [
                        {
                            type: "rich",
                            title: `${user.displayName} (@${user.name})${user.hasVerifiedBadge ? " ✔" : ""}`,
                            url: `https://www.roblox.com/users/${user.id}/profile`,
                            description: user.description ? user.description.slice(0, 300) : undefined,
                            color: user.isBanned ? 0xe2231a : 0x00a2ff,
                            fields: [
                                { name: "User ID", value: String(user.id), inline: true },
                                { name: "Joined", value: `<t:${created}:D> (<t:${created}:R>)`, inline: true },
                                { name: "Friends", value: n(user.friends), inline: true },
                                { name: "Followers", value: n(user.followers), inline: true },
                                ...(user.isBanned ? [{ name: "Status", value: "Banned", inline: true }] : [])
                            ],
                            ...(user.avatar ? { thumbnail: { url: user.avatar, proxyURL: user.avatar, width: 150, height: 150 } } : {}),
                            footer: { text: "rimalcord · RobloxLookup" }
                        } as any
                    ]
                });
            }
        }
    ]
});
