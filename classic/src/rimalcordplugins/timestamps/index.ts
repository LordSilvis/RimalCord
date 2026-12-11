/*
 * rimalcord, a Discord client mod
 * Copyright (c) 2026 Rimals
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { ApplicationCommandInputType, ApplicationCommandOptionType, findOption, sendBotMessage } from "@api/Commands";
import { Devs } from "@utils/constants";
import definePlugin from "@utils/types";

const UNITS: Record<string, number> = { s: 1, sec: 1, m: 60, min: 60, h: 3600, hr: 3600, d: 86400, w: 604800 };

/** "now", "in 2h 30m", "-1d", "18:30", "2026-12-24 18:00", "24.12.2026 18:00" or a unix time → unix seconds */
export function parseWhen(input: string, now = Date.now()): number | null {
    const s = input.trim().toLowerCase();
    if (!s || s === "now") return Math.floor(now / 1000);
    if (/^\d{9,11}$/.test(s)) return Number(s);
    if (/^\d{12,14}$/.test(s)) return Math.floor(Number(s) / 1000);

    const rel = s.replace(/^in\s+/, "").replace(/\s+ago$/, m => (s.startsWith("-") ? "" : m));
    const parts = [...rel.matchAll(/(-?\d+(?:\.\d+)?)\s*(s|sec|m|min|h|hr|d|w)\b/g)];
    if (parts.length && parts.map(p => p[0]).join("").replace(/\s/g, "") === rel.replace(/\s|ago/g, "")) {
        const sign = s.endsWith("ago") ? -1 : 1;
        const secs = parts.reduce((t, p) => t + Number(p[1]) * UNITS[p[2]], 0);
        return Math.floor(now / 1000 + sign * secs);
    }

    const time = s.match(/^(\d{1,2}):(\d{2})$/);
    if (time) {
        const d = new Date(now);
        d.setHours(Number(time[1]), Number(time[2]), 0, 0);
        if (d.getTime() < now) d.setDate(d.getDate() + 1);
        return Math.floor(d.getTime() / 1000);
    }

    const de = s.match(/^(\d{1,2})\.(\d{1,2})\.(\d{4})(?:\s+(\d{1,2}):(\d{2}))?$/);
    if (de) return Math.floor(new Date(Number(de[3]), Number(de[2]) - 1, Number(de[1]), Number(de[4] ?? 0), Number(de[5] ?? 0)).getTime() / 1000);

    const t = Date.parse(s.replace(" ", "T"));
    return Number.isNaN(t) ? null : Math.floor(t / 1000);
}

const STYLES: [string, string][] = [["t", "Short time"], ["T", "Long time"], ["d", "Short date"], ["D", "Long date"], ["f", "Date and time"], ["F", "Full"], ["R", "Relative"]];

export default definePlugin({
    name: "Timestamps",
    description: "Make Discord timestamps that show in everyone's own time zone: /timestamp in 2h, /timestamp 18:30 or /timestamp 24.12.2026 18:00.",
    tags: ["Commands", "Chat", "Utility"],
    authors: [Devs.Rimals],
    commands: [
        {
            name: "timestamp",
            description: "Get Discord timestamps for a time (now, in 2h 30m, 18:30, 24.12.2026 18:00)",
            inputType: ApplicationCommandInputType.BUILT_IN,
            options: [
                {
                    name: "when",
                    description: "now, in 2h 30m, 3d ago, 18:30, 2026-12-24 18:00 or 24.12.2026 18:00",
                    type: ApplicationCommandOptionType.STRING,
                    required: true
                }
            ],
            execute: (args, ctx) => {
                const when = findOption<string>(args, "when", "now");
                const unix = parseWhen(when);
                if (unix == null) {
                    sendBotMessage(ctx.channel.id, { content: `I can't read **${when}** as a time. Try \`in 2h\`, \`18:30\` or \`24.12.2026 18:00\`.` });
                    return;
                }
                sendBotMessage(ctx.channel.id, {
                    content: STYLES.map(([k, label]) => `${label}: <t:${unix}:${k}> · \`<t:${unix}:${k}>\``).join("\n")
                });
            }
        }
    ]
});
