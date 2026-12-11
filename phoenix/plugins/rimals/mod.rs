//! rimalcord's own plugins for Discord Phoenix: `/calc`, `/timestamp` and `/roblox`.
//!
//! Phoenix has no slash-command UI for mods, so (like the other command plugins here) these read
//! what you're about to send: a message that starts with the command is replaced by the answer.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::plugins::api::{HookCaps, NativePlugin, PluginContext, PluginSpec, mutate_json_content};

pub fn plugins() -> Vec<Box<dyn NativePlugin>> {
    vec![Box::new(Calculator), Box::new(Timestamps), Box::new(RobloxLookup)]
}

/// `"/cmd rest"` → `Some("rest")` (case-insensitive command, at least one space after it)
fn command_arg<'a>(content: &'a str, cmd: &str) -> Option<&'a str> {
    let t = content.trim();
    let head = t.get(..cmd.len())?;
    if !head.eq_ignore_ascii_case(cmd) {
        return None;
    }
    let rest = &t[cmd.len()..];
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim();
    (!rest.is_empty()).then_some(rest)
}

// ---------------------------------------------------------------------------
// Calculator
// ---------------------------------------------------------------------------

pub(crate) struct Calculator;

static CALCULATOR_SPEC: PluginSpec = PluginSpec {
    id: "rimalsCalculator",
    name: "Calculator",
    description: "Work out sums in the chat box: send /calc (12+8)*3 and it's replaced with the answer.",
    authors: &["Rimals"],
    tags: &["Commands", "Utility"],
    required: false,
    hidden: false,
    requires_restart: false,
    default_enabled: false,
    dependencies: &[],
    capabilities: HookCaps::OUTGOING_MESSAGE,
    settings: &[],
};

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            self.i += 1;
            let r = self.term()?;
            v = if op == b'+' { v + r } else { v - r };
        }
        Ok(v)
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.power()?;
        while let Some(op @ (b'*' | b'/' | b'%')) = self.peek() {
            self.i += 1;
            let r = self.power()?;
            v = match op {
                b'*' => v * r,
                b'/' => v / r,
                _ => v % r,
            };
        }
        Ok(v)
    }
    fn power(&mut self) -> Result<f64, String> {
        let b = self.unary()?;
        if self.peek() == Some(b'^') {
            self.i += 1;
            return Ok(b.powf(self.power()?));
        }
        Ok(b)
    }
    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'-') => {
                self.i += 1;
                Ok(-self.unary()?)
            }
            Some(b'+') => {
                self.i += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }
    fn atom(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'(') => {
                self.i += 1;
                let v = self.expr()?;
                if self.peek() != Some(b')') {
                    return Err("missing )".into());
                }
                self.i += 1;
                Ok(v)
            }
            Some(c) if c.is_ascii_digit() || c == b'.' => {
                let start = self.i;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == b'.') {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[start..self.i])
                    .ok()
                    .and_then(|n| n.parse().ok())
                    .ok_or_else(|| "bad number".to_owned())
            }
            Some(c) if c.is_ascii_alphabetic() => {
                let start = self.i;
                while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
                    self.i += 1;
                }
                let word = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
                match word {
                    "pi" => Ok(std::f64::consts::PI),
                    "e" => Ok(std::f64::consts::E),
                    _ => {
                        let f: fn(f64) -> f64 = match word {
                            "sqrt" => f64::sqrt,
                            "sin" => f64::sin,
                            "cos" => f64::cos,
                            "tan" => f64::tan,
                            "abs" => f64::abs,
                            "round" => f64::round,
                            "floor" => f64::floor,
                            "ceil" => f64::ceil,
                            "log" => f64::log10,
                            "ln" => f64::ln,
                            _ => return Err(format!("unknown \"{word}\"")),
                        };
                        Ok(f(self.atom()?))
                    }
                }
            }
            Some(c) => Err(format!("unexpected \"{}\"", c as char)),
            None => Err("unfinished sum".into()),
        }
    }
}

/// a small calculator without eval: numbers, + - * / % ^, brackets, sqrt/sin/cos/tan/log/ln, pi, e
pub(crate) fn calc(src: &str) -> Result<f64, String> {
    let cleaned: String = src
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '×' => '*',
            '÷' => '/',
            ',' => '.',
            c => c.to_ascii_lowercase(),
        })
        .collect();
    if cleaned.len() > 200 {
        return Err("too long".into());
    }
    let mut p = Parser { s: cleaned.as_bytes(), i: 0 };
    let v = p.expr()?;
    if p.i < p.s.len() {
        return Err(format!("unexpected \"{}\"", p.s[p.i] as char));
    }
    Ok(v)
}

fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return v.to_string();
    }
    let r = format!("{:.10}", v);
    let r = r.trim_end_matches('0').trim_end_matches('.');
    if r == "-0" { "0".into() } else { r.to_owned() }
}

impl NativePlugin for Calculator {
    fn spec(&self) -> &'static PluginSpec {
        &CALCULATOR_SPEC
    }
    fn on_outgoing_message(&self, msg: &mut Value, _ctx: &PluginContext<'_>) -> bool {
        mutate_json_content(msg, |c| {
            let sum = command_arg(c, "/calc")?;
            Some(match calc(sum) {
                Ok(v) => format!("`{sum}` = **{}**", fmt_num(v)),
                Err(e) => format!("`{sum}` (can't work that out: {e})"),
            })
        })
    }
}

// ---------------------------------------------------------------------------
// Timestamps
// ---------------------------------------------------------------------------

pub(crate) struct Timestamps;

static TIMESTAMPS_SPEC: PluginSpec = PluginSpec {
    id: "rimalsTimestamps",
    name: "Timestamps",
    description: "Send times that show in everyone's own time zone: /timestamp in 2h 30m, /timestamp 3d ago or a unix time.",
    authors: &["Rimals"],
    tags: &["Commands", "Chat", "Utility"],
    required: false,
    hidden: false,
    requires_restart: false,
    default_enabled: false,
    dependencies: &[],
    capabilities: HookCaps::OUTGOING_MESSAGE,
    settings: &[],
};

/// "now", "in 2h 30m", "3d ago", "-1h" or a unix time (seconds or ms) → unix seconds
pub(crate) fn parse_when(input: &str, now: i64) -> Option<i64> {
    let s = input.trim().to_ascii_lowercase();
    if s.is_empty() || s == "now" {
        return Some(now);
    }
    if s.chars().all(|c| c.is_ascii_digit()) {
        let n: i64 = s.parse().ok()?;
        return Some(if s.len() >= 12 { n / 1000 } else { n });
    }
    let ago = s.ends_with("ago");
    let body = s.trim_start_matches("in ").trim_end_matches("ago").trim();
    let mut total: i64 = 0;
    let mut num = String::new();
    let mut unit = String::new();
    let mut parts = 0;
    let flush = |num: &mut String, unit: &mut String, total: &mut i64, parts: &mut i32| -> Option<()> {
        if num.is_empty() {
            return if unit.is_empty() { Some(()) } else { None };
        }
        let n: f64 = num.parse().ok()?;
        let mult = match unit.as_str() {
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0,
            "d" | "day" | "days" => 86400.0,
            "w" | "week" | "weeks" => 604800.0,
            _ => return None,
        };
        *total += (n * mult) as i64;
        *parts += 1;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in body.chars() {
        if c.is_ascii_digit() || c == '.' || (c == '-' && num.is_empty() && unit.is_empty()) {
            if !unit.is_empty() {
                flush(&mut num, &mut unit, &mut total, &mut parts)?;
            }
            num.push(c);
        } else if c.is_ascii_alphabetic() {
            unit.push(c);
        } else if c.is_whitespace() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit, &mut total, &mut parts)?;
            }
        } else {
            return None;
        }
    }
    flush(&mut num, &mut unit, &mut total, &mut parts)?;
    if parts == 0 {
        return None;
    }
    Some(if ago { now - total } else { now + total })
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl NativePlugin for Timestamps {
    fn spec(&self) -> &'static PluginSpec {
        &TIMESTAMPS_SPEC
    }
    fn on_outgoing_message(&self, msg: &mut Value, _ctx: &PluginContext<'_>) -> bool {
        mutate_json_content(msg, |c| {
            let when = command_arg(c, "/timestamp")?;
            let t = parse_when(when, unix_now())?;
            Some(format!("<t:{t}:F> (<t:{t}:R>)"))
        })
    }
}

// ---------------------------------------------------------------------------
// RobloxLookup
// ---------------------------------------------------------------------------

pub(crate) struct RobloxLookup;

static ROBLOX_SPEC: PluginSpec = PluginSpec {
    id: "rimalsRobloxLookup",
    name: "RobloxLookup",
    description: "Send /roblox <username> and it becomes a short profile card: name, id, join date and a link to the profile.",
    authors: &["Rimals"],
    tags: &["Commands", "Utility"],
    required: false,
    hidden: false,
    requires_restart: false,
    default_enabled: false,
    dependencies: &[],
    capabilities: HookCaps::OUTGOING_MESSAGE,
    settings: &[],
};

fn roblox_profile(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 20 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).build();
    let id = if name.chars().all(|c| c.is_ascii_digit()) {
        name.parse::<u64>().ok()?
    } else {
        let found: Value = agent
            .post("https://users.roblox.com/v1/usernames/users")
            .send_json(serde_json::json!({ "usernames": [name], "excludeBannedUsers": false }))
            .ok()?
            .into_json()
            .ok()?;
        found.get("data")?.get(0)?.get("id")?.as_u64()?
    };
    let user: Value = agent.get(&format!("https://users.roblox.com/v1/users/{id}")).call().ok()?.into_json().ok()?;
    let display = user.get("displayName")?.as_str()?;
    let uname = user.get("name")?.as_str()?;
    let created = user.get("created").and_then(|v| v.as_str()).unwrap_or("");
    let joined = parse_iso_date(created).map(|t| format!(" · joined <t:{t}:D>")).unwrap_or_default();
    let banned = if user.get("isBanned").and_then(|v| v.as_bool()) == Some(true) { " · **banned**" } else { "" };
    Some(format!("**{display}** (@{uname}) · ID {id}{joined}{banned}\nhttps://www.roblox.com/users/{id}/profile"))
}

/// "2015-03-02T18:21:37.123Z" → unix seconds (UTC), no date crate needed
fn parse_iso_date(s: &str) -> Option<i64> {
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    let hh: i64 = s.get(11..13).and_then(|x| x.parse().ok()).unwrap_or(0);
    let mm: i64 = s.get(14..16).and_then(|x| x.parse().ok()).unwrap_or(0);
    // days from civil (howard hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hh * 3600 + mm * 60)
}

impl NativePlugin for RobloxLookup {
    fn spec(&self) -> &'static PluginSpec {
        &ROBLOX_SPEC
    }
    fn on_outgoing_message(&self, msg: &mut Value, _ctx: &PluginContext<'_>) -> bool {
        mutate_json_content(msg, |c| {
            let name = command_arg(c, "/roblox")?;
            Some(roblox_profile(name).unwrap_or_else(|| format!("No Roblox player called **{name}**.")))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calc_works() {
        assert_eq!(calc("(12+8)*3").unwrap(), 60.0);
        assert_eq!(calc("sqrt(144)").unwrap(), 12.0);
        assert_eq!(calc("2^3^2").unwrap(), 512.0);
        assert_eq!(calc("-3+5*2").unwrap(), 7.0);
        assert!(calc("2+").is_err());
        assert_eq!(fmt_num(2.5), "2.5");
    }

    #[test]
    fn when_works() {
        assert_eq!(parse_when("now", 1000), Some(1000));
        assert_eq!(parse_when("in 2h 30m", 0), Some(9000));
        assert_eq!(parse_when("3d ago", 300000), Some(300000 - 259200));
        assert_eq!(parse_when("1800000000", 0), Some(1800000000));
        assert_eq!(parse_when("banana", 0), None);
    }

    #[test]
    fn iso_date() {
        assert_eq!(parse_iso_date("1970-01-02T00:00:00Z"), Some(86400));
        assert_eq!(parse_iso_date("2026-12-11T12:00:00.000Z"), Some(1796990400));
    }

    #[test]
    fn command_arg_needs_space() {
        assert_eq!(command_arg("/calc 1+1", "/calc"), Some("1+1"));
        assert_eq!(command_arg("/calculator", "/calc"), None);
        assert_eq!(command_arg("/CALC 2", "/calc"), Some("2"));
    }
}
