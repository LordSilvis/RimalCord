/*
 * rimalcord, a Discord client mod
 * Copyright (c) 2026 Rimals
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

// runs in discord's main process: roblox's api doesn't allow requests from the discord window (cors), from here it does

export interface RobloxUser {
    id: number;
    name: string;
    displayName: string;
    description: string;
    created: string;
    isBanned: boolean;
    hasVerifiedBadge: boolean;
    avatar: string | null;
    friends: number | null;
    followers: number | null;
}

async function json(url: string, init?: RequestInit) {
    const res = await fetch(url, { ...init, headers: { "Content-Type": "application/json", ...init?.headers } });
    if (!res.ok) throw new Error(`Roblox answered ${res.status}`);
    return res.json();
}

export async function lookup(_: unknown, query: string): Promise<RobloxUser | null> {
    const q = String(query).trim();
    if (!/^[A-Za-z0-9_]{1,20}$/.test(q)) return null;

    let id = /^\d+$/.test(q) ? Number(q) : 0;
    if (!id) {
        const found = await json("https://users.roblox.com/v1/usernames/users", {
            method: "POST",
            body: JSON.stringify({ usernames: [q], excludeBannedUsers: false })
        });
        id = found?.data?.[0]?.id ?? 0;
        if (!id) return null;
    }

    const user = await json(`https://users.roblox.com/v1/users/${id}`);
    const [thumb, friends, followers] = await Promise.all([
        json(`https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds=${id}&size=150x150&format=Png&isCircular=false`).catch(() => null),
        json(`https://friends.roblox.com/v1/users/${id}/friends/count`).catch(() => null),
        json(`https://friends.roblox.com/v1/users/${id}/followers/count`).catch(() => null)
    ]);

    return {
        id: user.id,
        name: user.name,
        displayName: user.displayName,
        description: user.description ?? "",
        created: user.created,
        isBanned: !!user.isBanned,
        hasVerifiedBadge: !!user.hasVerifiedBadge,
        avatar: thumb?.data?.[0]?.imageUrl ?? null,
        friends: friends?.count ?? null,
        followers: followers?.count ?? null
    };
}
