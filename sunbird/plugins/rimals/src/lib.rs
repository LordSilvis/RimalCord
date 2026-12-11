//! RimalCord's own plugin for the new Phoenix engine: /roblox, /robloxgame and /calc.
//! Answers are only shown to you.

use std::cell::RefCell;

use sunbird::plugin::{
   commands::{
      Argument,
      Command,
      Outcome,
      Parameter,
      ParameterKind,
      Value,
      declare,
   },
   host::now,
   http::{
      Method,
      Request,
      fetch,
   },
   types::Place,
};

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Roblox,
   Game,
   Calc,
   Roll,
   Coin,
   Choose,
   Mock,
}

struct Held {
   _commands: Vec<Command>,
}

thread_local! {
   static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

// ---------- roblox ----------

#[derive(sunbird_sdk::FromJson)]
struct Found {
   #[json(default)]
   data: Vec<FoundUser>,
}

#[derive(sunbird_sdk::FromJson)]
struct FoundUser {
   id: u64,
}

#[derive(sunbird_sdk::FromJson)]
struct User {
   id:          u64,
   name:        String,
   #[json(rename = "displayName")]
   display:     String,
   #[json(default)]
   description: String,
   #[json(default)]
   created:     String,
   #[json(rename = "isBanned", default)]
   banned:      bool,
   #[json(rename = "hasVerifiedBadge", default)]
   verified:    bool,
}

#[derive(sunbird_sdk::FromJson)]
struct Count {
   count: u64,
}

#[derive(sunbird_sdk::FromJson)]
struct Universe {
   #[json(rename = "universeId")]
   universe: u64,
}

#[derive(sunbird_sdk::FromJson)]
struct Games {
   #[json(default)]
   data: Vec<Game>,
}

#[derive(sunbird_sdk::FromJson)]
struct Creator {
   name: String,
}

#[derive(sunbird_sdk::FromJson)]
struct Game {
   #[json(rename = "rootPlaceId")]
   place:     u64,
   name:      String,
   creator:   Creator,
   #[json(default)]
   playing:   u64,
   #[json(default)]
   visits:    u64,
   #[json(rename = "favoritedCount", default)]
   favorites: u64,
   #[json(rename = "maxPlayers", default)]
   max:       u64,
}

#[derive(sunbird_sdk::FromJson)]
struct Search {
   #[json(rename = "searchResults", default)]
   results: Vec<SearchGroup>,
}

#[derive(sunbird_sdk::FromJson)]
struct SearchGroup {
   #[json(default)]
   contents: Vec<SearchHit>,
}

#[derive(sunbird_sdk::FromJson)]
struct SearchHit {
   #[json(rename = "universeId", default)]
   universe: u64,
}

async fn get(url: &str) -> Option<String> {
   http(Method::Get, url, None).await
}

async fn http(method: Method, url: &str, body: Option<String>) -> Option<String> {
   let response = fetch(Request {
      method,
      url: url.to_owned(),
      headers: vec![
         ("Accept".to_owned(), "application/json".to_owned()),
         ("Content-Type".to_owned(), "application/json".to_owned()),
      ],
      body: body.map(String::into_bytes),
   })
   .await
   .ok()?;
   (200..300)
      .contains(&response.status)
      .then(|| String::from_utf8_lossy(&response.body).into_owned())
}

fn n(v: u64) -> String {
   let s = v.to_string();
   let mut out = String::new();
   for (i, c) in s.chars().enumerate() {
      if i > 0 && (s.len() - i) % 3 == 0 {
         out.push(',');
      }
      out.push(c);
   }
   out
}

fn valid_name(q: &str) -> bool {
   !q.is_empty() && q.len() <= 20 && q.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

async fn roblox(query: &str) -> String {
   let q = query.trim();
   if !valid_name(q) {
      return "That isn't a Roblox username or user id.".to_owned();
   }
   let id = if let Ok(id) = q.parse::<u64>() {
      id
   } else {
      let body = format!("{{\"usernames\":[\"{q}\"],\"excludeBannedUsers\":false}}");
      let Some(found) = http(Method::Post, "https://users.roblox.com/v1/usernames/users", Some(body))
         .await
         .and_then(|t| Found::parse(&t))
      else {
         return "Couldn't reach Roblox right now.".to_owned();
      };
      match found.data.first() {
         Some(user) => user.id,
         None => return format!("No Roblox player called **{q}**."),
      }
   };
   let Some(user) = get(&format!("https://users.roblox.com/v1/users/{id}"))
      .await
      .and_then(|t| User::parse(&t))
   else {
      return format!("No Roblox player with the id **{id}**.");
   };
   let friends = get(&format!("https://friends.roblox.com/v1/users/{id}/friends/count"))
      .await
      .and_then(|t| Count::parse(&t))
      .map_or_else(|| "?".to_owned(), |c| n(c.count));
   let followers = get(&format!("https://friends.roblox.com/v1/users/{id}/followers/count"))
      .await
      .and_then(|t| Count::parse(&t))
      .map_or_else(|| "?".to_owned(), |c| n(c.count));
   let joined = user.created.get(..10).unwrap_or("?");
   let mut out = format!(
      "**{}** (@{}){}{}\n",
      user.display,
      user.name,
      if user.verified { " ✔" } else { "" },
      if user.banned { " · banned" } else { "" }
   );
   out.push_str(&format!(
      "Joined {joined} · {friends} friends · {followers} followers · id {}\n",
      user.id
   ));
   let about = user.description.trim();
   if !about.is_empty() {
      let short: String = about.chars().take(200).collect();
      out.push_str(&format!("> {}\n", short.replace('\n', " ")));
   }
   out.push_str(&format!("<https://www.roblox.com/users/{}/profile>\n-# RimalCord · /roblox", user.id));
   out
}

async fn game(query: &str) -> String {
   let q = query.trim();
   if q.is_empty() || q.len() > 80 {
      return "Type a game name, place id or roblox.com/games link.".to_owned();
   }
   let place = q
      .split("roblox.com/games/")
      .nth(1)
      .map(|rest| rest.chars().take_while(char::is_ascii_digit).collect::<String>())
      .filter(|s| !s.is_empty())
      .or_else(|| q.bytes().all(|b| b.is_ascii_digit()).then(|| q.to_owned()));
   let mut universe = 0;
   if let Some(place) = place {
      if let Some(u) = get(&format!("https://apis.roblox.com/universes/v1/places/{place}/universe"))
         .await
         .and_then(|t| Universe::parse(&t))
      {
         universe = u.universe;
      }
   }
   if universe == 0 {
      let term: String = q
         .bytes()
         .map(|b| {
            if b.is_ascii_alphanumeric() {
               (b as char).to_string()
            } else {
               format!("%{b:02X}")
            }
         })
         .collect();
      let Some(found) = get(&format!(
         "https://apis.roblox.com/search-api/omni-search?searchQuery={term}&sessionId=rimalcord&pageType=all"
      ))
      .await
      .and_then(|t| Search::parse(&t)) else {
         return "Couldn't reach Roblox right now.".to_owned();
      };
      universe = found
         .results
         .iter()
         .flat_map(|g| g.contents.iter())
         .map(|h| h.universe)
         .find(|u| *u != 0)
         .unwrap_or(0);
   }
   if universe == 0 {
      return format!("No Roblox game found for **{q}**.");
   }
   let Some(game) = get(&format!("https://games.roblox.com/v1/games?universeIds={universe}"))
      .await
      .and_then(|t| Games::parse(&t))
      .and_then(|g| g.data.into_iter().next())
   else {
      return "Couldn't load that game.".to_owned();
   };
   format!(
      "**{}** by {}\n{} playing now · {} visits · {} favorites · {} per server\n<https://www.roblox.com/games/{}>\n-# RimalCord · /robloxgame",
      game.name,
      game.creator.name,
      n(game.playing),
      n(game.visits),
      n(game.favorites),
      game.max,
      game.place
   )
}

// ---------- calculator (no eval: + - * / % ^, brackets, a few functions, pi and e) ----------

struct Calc<'a> {
   s: &'a [u8],
   i: usize,
}

impl Calc<'_> {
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
      let mut v = self.unary()?;
      while let Some(op @ (b'*' | b'/' | b'%')) = self.peek() {
         self.i += 1;
         let r = self.unary()?;
         v = match op {
            b'*' => v * r,
            b'/' => v / r,
            _ => v % r,
         };
      }
      Ok(v)
   }

   fn power(&mut self) -> Result<f64, String> {
      let base = self.atom()?;
      if self.peek() == Some(b'^') {
         self.i += 1;
         let exp = self.unary()?;
         return Ok(base.powf(exp));
      }
      Ok(base)
   }

   fn unary(&mut self) -> Result<f64, String> {
      match self.peek() {
         Some(b'-') => {
            self.i += 1;
            Ok(-self.unary()?)
         },
         Some(b'+') => {
            self.i += 1;
            self.unary()
         },
         _ => self.power(),
      }
   }

   fn atom(&mut self) -> Result<f64, String> {
      match self.peek() {
         Some(b'(') => {
            self.i += 1;
            let v = self.expr()?;
            if self.peek() != Some(b')') {
               return Err("missing )".to_owned());
            }
            self.i += 1;
            Ok(v)
         },
         Some(c) if c.is_ascii_digit() || c == b'.' => {
            let start = self.i;
            while self.peek().is_some_and(|c| c.is_ascii_digit() || c == b'.') {
               self.i += 1;
            }
            std::str::from_utf8(&self.s[start..self.i])
               .ok()
               .and_then(|t| t.parse::<f64>().ok())
               .ok_or_else(|| "bad number".to_owned())
         },
         Some(c) if c.is_ascii_alphabetic() => {
            let start = self.i;
            while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
               self.i += 1;
            }
            let name = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
            match name {
               "pi" => return Ok(std::f64::consts::PI),
               "e" => return Ok(std::f64::consts::E),
               _ => {},
            }
            let x = self.atom()?;
            Ok(match name {
               "sqrt" => x.sqrt(),
               "sin" => x.sin(),
               "cos" => x.cos(),
               "tan" => x.tan(),
               "abs" => x.abs(),
               "round" => x.round(),
               "floor" => x.floor(),
               "ceil" => x.ceil(),
               "log" => x.log10(),
               "ln" => x.ln(),
               _ => return Err(format!("unknown \"{name}\"")),
            })
         },
         Some(c) => Err(format!("unexpected \"{}\"", c as char)),
         None => Err("unfinished sum".to_owned()),
      }
   }
}

pub fn calc(src: &str) -> Result<f64, String> {
   let clean: String = src
      .chars()
      .filter(|c| !c.is_whitespace())
      .map(|c| match c {
         '×' => '*',
         '÷' => '/',
         ',' => '.',
         c => c.to_ascii_lowercase(),
      })
      .collect();
   let mut p = Calc { s: clean.as_bytes(), i: 0 };
   let v = p.expr()?;
   if p.i != p.s.len() {
      return Err(format!("unexpected \"{}\"", p.s[p.i] as char));
   }
   if !v.is_finite() {
      return Err("that's not a number".to_owned());
   }
   Ok(v)
}

// ---------- fun ones, sent as you so everyone sees the result ----------

thread_local! {
   static SEED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// splitmix64, seeded from the clock: plenty for dice and coins.
fn random() -> u64 {
   SEED.with(|seed| {
      let mut z = seed.get().wrapping_add(now()).wrapping_add(0x9E37_79B9_7F4A_7C15);
      seed.set(z);
      z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
      z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
      z ^ (z >> 31)
   })
}

fn below(n: u64) -> u64 {
   if n == 0 { 0 } else { random() % n }
}

/// `2d6`, `d20`, `3d8+2` or just `6`.
pub fn roll(spec: &str) -> Result<String, String> {
   let spec = spec.trim().to_ascii_lowercase().replace(' ', "");
   let spec = if spec.is_empty() { "1d6".to_owned() } else { spec };
   let (dice, bonus) = match spec.split_once(['+', '-']) {
      Some((dice, n)) => {
         let n: i64 = n.parse().map_err(|_| "the bonus isn't a number".to_owned())?;
         (dice.to_owned(), if spec.contains('-') { -n } else { n })
      },
      None => (spec.clone(), 0),
   };
   let (count, sides) = match dice.split_once('d') {
      Some((c, s)) => (if c.is_empty() { 1 } else { c.parse::<u64>().map_err(|_| "like 2d6".to_owned())? }, s.parse::<u64>().map_err(|_| "like 2d6".to_owned())?),
      None => (1, dice.parse::<u64>().map_err(|_| "like 2d6".to_owned())?),
   };
   if !(1..=50).contains(&count) || !(2..=1000).contains(&sides) {
      return Err("1 to 50 dice with 2 to 1000 sides".to_owned());
   }
   let rolls: Vec<u64> = (0..count).map(|_| below(sides) + 1).collect();
   let total = rolls.iter().sum::<u64>() as i64 + bonus;
   let shown = rolls.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
   let extra = match bonus {
      0 => String::new(),
      b if b > 0 => format!(" + {b}"),
      b => format!(" - {}", -b),
   };
   Ok(if count == 1 && bonus == 0 {
      format!("🎲 rolled a d{sides}: **{total}**")
   } else {
      format!("🎲 rolled {count}d{sides}{extra}: [{shown}]{extra} = **{total}**")
   })
}

/// "pizza, burger, sushi" or "pizza | burger" or "pizza or burger".
fn choose(list: &str) -> Option<String> {
   let options: Vec<&str> = list
      .split(|c| c == ',' || c == '|')
      .flat_map(|part| part.split(" or "))
      .map(str::trim)
      .filter(|part| !part.is_empty())
      .collect();
   (options.len() >= 2).then(|| format!("🤔 I pick: **{}**", options[below(options.len() as u64) as usize]))
}

/// sPoNgEbOb text
pub fn mock(text: &str) -> String {
   let mut upper = false;
   text.chars()
      .map(|c| {
         if c.is_alphabetic() {
            upper = !upper;
            if upper { c.to_uppercase().next().unwrap_or(c) } else { c.to_lowercase().next().unwrap_or(c) }
         } else {
            c
         }
      })
      .collect()
}

fn text(arguments: &[Argument], name: &str) -> String {
   arguments
      .iter()
      .find(|a| a.name == name)
      .and_then(|a| match &a.value {
         Value::Text(t) => Some(t.clone()),
         _ => None,
      })
      .unwrap_or_default()
}

fn param(name: &str, description: &str) -> Parameter {
   Parameter {
      name:        name.to_owned(),
      description: description.to_owned(),
      kind:        ParameterKind::Text,
      required:    true,
   }
}

struct Rimals;

#[sunbird_sdk::plugin(
   tags: Hook,
   grants: [http],
   description: "RimalCord's own commands: /roblox, /robloxgame and /calc (only you see those), plus /roll, /coinflip, /choose and /mock for everyone.",
   version: "0.2.0",
   author: "Rimals",
)]
impl Plugin for Rimals {
   async fn init() -> Result<(), String> {
      let commands = [
         declare(Hook::Roblox.into(), "roblox", "Look up a Roblox player", None, &[param("user", "Username or user id")]),
         declare(Hook::Game.into(), "robloxgame", "Look up a Roblox game", None, &[param("game", "Game name, place id or link")]),
         declare(Hook::Calc.into(), "calc", "Work out a sum", None, &[param("sum", "Like 12*(3+4)^2 or sqrt(2)")]),
         declare(Hook::Roll.into(), "roll", "Roll dice, everyone sees it", None, &[param("dice", "Like d20, 2d6 or 3d8+2")]),
         declare(Hook::Coin.into(), "coinflip", "Flip a coin, everyone sees it", None, &[]),
         declare(Hook::Choose.into(), "choose", "Let RimalCord pick one for you", None, &[param("options", "Like pizza, burger, sushi")]),
         declare(Hook::Mock.into(), "mock", "sEnD tExT lIkE tHiS", None, &[param("text", "What to send")]),
      ]
      .into_iter()
      .filter_map(Result::ok)
      .collect();
      HELD.set(Some(Held { _commands: commands }));
      Ok(())
   }

   async fn command_with(tag: Hook, arguments: Vec<Argument>, _place: Place) -> Outcome {
      match tag {
         Hook::Roll => {
            return match roll(&text(&arguments, "dice")) {
               Ok(done) => Outcome::Send(done),
               Err(err) => Outcome::Reply(format!("Couldn't roll that: {err}")),
            };
         },
         Hook::Coin => return Outcome::Send(format!("🪙 flipped a coin: **{}**", if below(2) == 0 { "Heads" } else { "Tails" })),
         Hook::Choose => {
            return choose(&text(&arguments, "options")).map_or_else(
               || Outcome::Reply("Give me at least two options, like pizza, burger, sushi".to_owned()),
               Outcome::Send,
            );
         },
         Hook::Mock => {
            let said = text(&arguments, "text");
            return if said.trim().is_empty() { Outcome::Reply("Type something to mock".to_owned()) } else { Outcome::Send(mock(&said)) };
         },
         _ => {},
      }
      Outcome::Reply(match tag {
         Hook::Roblox => roblox(&text(&arguments, "user")).await,
         Hook::Game => game(&text(&arguments, "game")).await,
         Hook::Calc => {
            let sum = text(&arguments, "sum");
            match calc(&sum) {
               Ok(v) => {
                  let shown = if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
                     format!("{}", v.round())
                  } else {
                     format!("{v:.10}").trim_end_matches('0').to_owned()
                  };
                  format!("{sum} = **{shown}**")
               },
               Err(e) => format!("Couldn't work out `{sum}`: {e}"),
            }
         },
         Hook::Roll | Hook::Coin | Hook::Choose | Hook::Mock => String::new(),
      })
   }
}

#[cfg(test)]
mod tests {
   #[test]
   fn sums() {
      assert_eq!(super::calc("2+2").unwrap(), 4.0);
      assert_eq!(super::calc("12*(3+4)^2").unwrap(), 588.0);
      assert!((super::calc("sqrt(2)").unwrap() - std::f64::consts::SQRT_2).abs() < 1e-12);
      assert_eq!(super::calc("-3^2").unwrap(), -9.0);
      assert!(super::calc("2+").is_err());
   }
}
