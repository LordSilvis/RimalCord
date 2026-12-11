/*
 * rimalcord, a Discord client mod
 * Copyright (c) 2026 Rimals
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { ApplicationCommandInputType, ApplicationCommandOptionType, findOption, sendBotMessage } from "@api/Commands";
import { Devs } from "@utils/constants";
import definePlugin, { PluginNative } from "@utils/types";

const Native = VencordNative.pluginHelpers.RobloxGames as PluginNative<typeof import("./native")>;

const n = (v: number) => v.toLocaleString();
const ts = (iso: string) => Math.round(new Date(iso).getTime() / 1000);

export default definePlugin({
    name: "RobloxGames",
    description: "Look up any Roblox game with /robloxgame: by name, place id or link. Shows who made it, players right now, visits, favorites and its icon. Only you see the answer.",
    tags: ["Commands", "Utility"],
    authors: [Devs.Rimals],
    commands: [
        {
            name: "robloxgame",
            description: "Look up a Roblox game by name, place id or link",
            inputType: ApplicationCommandInputType.BUILT_IN,
            options: [
                {
                    name: "game",
                    description: "Game name, place id or roblox.com/games link",
                    type: ApplicationCommandOptionType.STRING,
                    required: true
                }
            ],
            execute: async (args, ctx) => {
                const query = findOption<string>(args, "game", "");
                let game: Awaited<ReturnType<typeof Native.lookup>> = null;
                try {
                    game = await Native.lookup(query);
                } catch (e) {
                    sendBotMessage(ctx.channel.id, { content: `Couldn't reach Roblox right now (${(e as Error).message}).` });
                    return;
                }
                if (!game) {
                    sendBotMessage(ctx.channel.id, { content: `No Roblox game found for **${query}**.` });
                    return;
                }
                sendBotMessage(ctx.channel.id, {
                    embeds: [
                        {
                            type: "rich",
                            title: game.name,
                            url: `https://www.roblox.com/games/${game.placeId}`,
                            description: game.description ? game.description.slice(0, 300) : undefined,
                            color: 0x02b757,
                            fields: [
                                { name: "Made by", value: `${game.creator}${game.creatorType === "Group" ? " (group)" : ""}`, inline: true },
                                { name: "Playing now", value: n(game.playing), inline: true },
                                { name: "Visits", value: n(game.visits), inline: true },
                                { name: "Favorites", value: n(game.favorites), inline: true },
                                { name: "Server size", value: game.maxPlayers ? String(game.maxPlayers) : "?", inline: true },
                                { name: "Place ID", value: String(game.placeId), inline: true },
                                { name: "Created", value: `<t:${ts(game.created)}:D>`, inline: true },
                                { name: "Updated", value: `<t:${ts(game.updated)}:R>`, inline: true }
                            ],
                            ...(game.icon ? { thumbnail: { url: game.icon, proxyURL: game.icon, width: 150, height: 150 } } : {}),
                            footer: { text: "RimalCord · RobloxGames" }
                        } as any
                    ]
                });
            }
        }
    ]
});
