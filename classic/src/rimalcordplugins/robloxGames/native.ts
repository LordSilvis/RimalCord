/*
 * rimalcord, a Discord client mod
 * Copyright (c) 2026 Rimals
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

// runs in discord's main process: roblox's api doesn't allow requests from the discord window (cors), from here it does

export interface RobloxGame {
    universeId: number;
    placeId: number;
    name: string;
    description: string;
    creator: string;
    creatorType: string;
    playing: number;
    visits: number;
    favorites: number;
    maxPlayers: number;
    created: string;
    updated: string;
    genre: string;
    icon: string | null;
}

async function json(url: string) {
    const res = await fetch(url, { headers: { Accept: "application/json" } });
    if (!res.ok) throw new Error(`Roblox answered ${res.status}`);
    return res.json();
}

/** a place id (the number in a game link), or a name to search for */
async function findUniverse(query: string): Promise<number | null> {
    const q = String(query).trim();
    const link = q.match(/roblox\.com\/games\/(\d+)/);
    const placeId = link ? link[1] : /^\d{3,20}$/.test(q) ? q : null;
    if (placeId) {
        const u = await json(`https://apis.roblox.com/universes/v1/places/${placeId}/universe`).catch(() => null);
        if (u?.universeId) return u.universeId;
    }
    if (!q || q.length > 60) return null;
    const session = Math.random().toString(36).slice(2);
    const found = await json(`https://apis.roblox.com/search-api/omni-search?searchQuery=${encodeURIComponent(q)}&sessionId=${session}&pageType=all`);
    for (const group of found?.searchResults ?? []) {
        for (const c of group?.contents ?? []) {
            if (c?.universeId) return c.universeId;
        }
    }
    return null;
}

export async function lookup(_: unknown, query: string): Promise<RobloxGame | null> {
    const universeId = await findUniverse(query);
    if (!universeId) return null;
    const [games, icons] = await Promise.all([
        json(`https://games.roblox.com/v1/games?universeIds=${universeId}`),
        json(`https://thumbnails.roblox.com/v1/games/icons?universeIds=${universeId}&size=150x150&format=Png&isCircular=false`).catch(() => null)
    ]);
    const g = games?.data?.[0];
    if (!g) return null;
    return {
        universeId,
        placeId: g.rootPlaceId,
        name: g.name,
        description: String(g.description ?? ""),
        creator: g.creator?.name ?? "?",
        creatorType: g.creator?.type ?? "",
        playing: g.playing ?? 0,
        visits: g.visits ?? 0,
        favorites: g.favoritedCount ?? 0,
        maxPlayers: g.maxPlayers ?? 0,
        created: g.created,
        updated: g.updated,
        genre: g.genre ?? "",
        icon: icons?.data?.[0]?.imageUrl ?? null
    };
}
