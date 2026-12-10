/*
 * rimalcord, a Discord client mod
 * Copyright (c) 2026 Rimals
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { ApplicationCommandInputType, ApplicationCommandOptionType, findOption, sendBotMessage } from "@api/Commands";
import { Devs } from "@utils/constants";
import definePlugin from "@utils/types";

// a small calculator without eval: numbers, + - * / % ^, brackets, sqrt/sin/cos/tan/log/ln/abs/round, pi and e
const FUNCS: Record<string, (x: number) => number> = {
    sqrt: Math.sqrt, sin: Math.sin, cos: Math.cos, tan: Math.tan, abs: Math.abs, round: Math.round,
    floor: Math.floor, ceil: Math.ceil, log: Math.log10, ln: Math.log
};

export function calc(src: string): number {
    const s = src.replace(/\s+/g, "").replace(/×/g, "*").replace(/÷/g, "/").replace(/,/g, ".").toLowerCase();
    let i = 0;
    const peek = () => s[i];
    const fail = (): never => { throw new Error(i < s.length ? `unexpected "${s[i]}"` : "unfinished sum"); };

    function expr(): number {
        let v = term();
        while (peek() === "+" || peek() === "-") v = s[i++] === "+" ? v + term() : v - term();
        return v;
    }
    function term(): number {
        let v = power();
        while (peek() === "*" || peek() === "/" || peek() === "%") {
            const op = s[i++];
            const r = power();
            v = op === "*" ? v * r : op === "/" ? v / r : v % r;
        }
        return v;
    }
    function power(): number {
        const b = unary();
        if (peek() === "^") { i++; return Math.pow(b, power()); }
        return b;
    }
    function unary(): number {
        if (peek() === "-") { i++; return -unary(); }
        if (peek() === "+") { i++; return unary(); }
        return atom();
    }
    function atom(): number {
        if (peek() === "(") {
            i++;
            const v = expr();
            if (s[i++] !== ")") fail();
            return v;
        }
        const num = s.slice(i).match(/^\d+(\.\d+)?(e[+-]?\d+)?/);
        if (num) { i += num[0].length; return Number(num[0]); }
        const word = s.slice(i).match(/^[a-z]+/);
        if (word) {
            i += word[0].length;
            if (word[0] === "pi") return Math.PI;
            if (word[0] === "e") return Math.E;
            const f = FUNCS[word[0]];
            if (!f) throw new Error(`unknown "${word[0]}"`);
            return f(atom());
        }
        return fail();
    }

    const v = expr();
    if (i < s.length) fail();
    return v;
}

export default definePlugin({
    name: "Calculator",
    description: "Work out sums right in the chat box with /calc, like /calc (12+8)*3 or /calc sqrt(144). Only you see the answer.",
    tags: ["Commands", "Utility"],
    authors: [Devs.Rimals],
    commands: [
        {
            name: "calc",
            description: "Work out a sum: + - * / % ^, brackets, sqrt, sin, cos, log, pi",
            inputType: ApplicationCommandInputType.BUILT_IN,
            options: [
                {
                    name: "sum",
                    description: "For example (12+8)*3 or sqrt(144)",
                    type: ApplicationCommandOptionType.STRING,
                    required: true
                }
            ],
            execute: (args, ctx) => {
                const sum = findOption<string>(args, "sum", "");
                try {
                    const r = calc(sum);
                    const out = Number.isFinite(r) ? Number(r.toPrecision(12)).toLocaleString("en-US", { maximumFractionDigits: 10 }) : String(r);
                    sendBotMessage(ctx.channel.id, { content: `\`${sum}\` = **${out}**` });
                } catch (e) {
                    sendBotMessage(ctx.channel.id, { content: `Can't work out \`${sum}\`: ${(e as Error).message}.` });
                }
            }
        }
    ]
});
