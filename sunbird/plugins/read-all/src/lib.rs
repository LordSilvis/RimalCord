use std::cell::{
   Cell,
   RefCell,
};

use exports::sunbird::plugin::ui_handler;
use sunbird::plugin::{
   discord::get,
   discord_write::{
      Write,
      WriteMethod,
      command,
      send,
   },
   json::Value,
   log::{
      Level,
      write,
   },
   ui::{
      Button,
      ButtonStyle,
      Component,
      Mounted,
      Node,
      mount,
      toast,
   },
};
use sunbird_sdk::Slot;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "includeMuted",
      title = "Include muted servers",
      description = "When off, muted servers are skipped",
      default = true
   )]
   include_muted:         bool,
   #[setting(
      key = "blacklistedGuildIds",
      title = "Blacklisted server IDs",
      description = "Comma-separated server IDs to skip",
      default = ""
   )]
   blacklisted_guild_ids: String,
}

#[derive(sunbird_sdk::ToJson)]
struct Args {
   guild_ids: Vec<String>,
}

#[derive(sunbird_sdk::ToJson)]
struct GuildArg {
   guild_id: String,
}

thread_local! {
   static BUTTON: RefCell<Option<Mounted>> = const { RefCell::new(None) };
   static BUSY: Cell<bool> = const { Cell::new(false) };
}

fn look() -> Component {
   Component::Button(Button {
      label:    "Read All".to_owned(),
      icon:     None,
      style:    ButtonStyle::Secondary,
      active:   false,
      disabled: false,
   })
}

fn plural(count: usize, word: &str) -> String {
   let ending = if count == 1 { "" } else { "s" };
   format!("{count} {word}{ending}")
}

async fn is_muted(guild_id: &str) -> Result<bool, String> {
   let args = GuildArg {
      guild_id: guild_id.to_owned(),
   }
   .to_json();
   let raw = command("guild_mute_settings".to_owned(), args).await?;
   let state = Value::parse(&raw)
      .ok_or("mute settings are not JSON")?
      .get("state");
   let flag = |name: &str| {
      state
         .as_ref()
         .and_then(|state| state.get(name))
         .and_then(|value| value.boolean())
   };
   Ok(flag("muted") == Some(true) && flag("expired") != Some(true))
}

async fn read_all() -> Result<(), String> {
   // `list_unread_channels` leaves out muted channels and servers, pinged or
   // not, so it cannot say which servers to mark.
   let raw = command("list_guilds".to_owned(), "{}".to_owned()).await?;
   let servers = Value::parse(&raw)
      .ok_or("servers are not JSON")?
      .items()
      .into_iter()
      .filter(|server| {
         let unread = server.get("unread").and_then(|unread| unread.boolean()) == Some(true);
         unread
            || server
               .get("mentions")
               .and_then(|mentions| mentions.unsigned())
               .is_some_and(|mentions| mentions > 0)
      })
      .filter_map(|server| server.get("id")?.text())
      .collect::<Vec<String>>();

   let raw = command("list_unread_channels".to_owned(), "{}".to_owned()).await?;
   let dms = Value::parse(&raw)
      .ok_or("unread channels are not JSON")?
      .items()
      .iter()
      .filter(|entry| {
         entry
            .get("guild_id")
            .and_then(|id| id.text())
            .is_none_or(|id| id.is_empty())
      })
      .count();

   let options = Options::load();
   let blacklist = options
      .blacklisted_guild_ids
      .split(',')
      .map(str::trim)
      .filter(|id| !id.is_empty())
      .collect::<Vec<_>>();
   let candidates = servers
      .iter()
      .filter(|id| !blacklist.contains(&id.as_str()))
      .cloned()
      .collect::<Vec<_>>();
   let blacklisted = servers.len() - candidates.len();

   let mut eligible = Vec::with_capacity(candidates.len());
   for guild_id in candidates {
      if options.include_muted || !is_muted(&guild_id).await? {
         eligible.push(guild_id);
      }
   }
   let muted = servers.len() - blacklisted - eligible.len();

   let skipped = [(blacklisted, "blacklisted"), (muted, "muted")]
      .into_iter()
      .filter(|&(count, _)| count > 0)
      .map(|(count, why)| format!("{count} {why}"))
      .collect::<Vec<_>>()
      .join(", ");

   if eligible.is_empty() {
      if !skipped.is_empty() {
         toast(&format!("No servers marked as read ({skipped})"));
      } else if dms > 0 {
         toast(&format!(
            "No unread servers ({} left untouched)",
            plural(dms, "unread DM")
         ));
      } else {
         toast("No unread servers");
      }
      return Ok(());
   }

   let count = eligible.len();
   command(
      "ack_guilds".to_owned(),
      Args {
         guild_ids: eligible,
      }
      .to_json(),
   )
   .await?;
   let suffix = if skipped.is_empty() {
      String::new()
   } else {
      format!(" ({skipped} skipped)")
   };
   toast(&format!(
      "Marked {} as read{suffix}",
      plural(count, "server")
   ));
   Ok(())
}

// ---------- rimalcord: when this Discord has no command layer ----------
// Some Discord builds don't let RimalCord find the client's own named commands (`list_guilds`, `ack_guilds`).
// Then it does what Discord's own "Mark as read" does over the API: it reads each server's channels and marks
// their newest message as read, a hundred channels at a time.

/// Channel kinds that hold messages: text, voice text, announcement, thread kinds, stage text and forum posts.
const READABLE: [u64; 8] = [0, 2, 5, 10, 11, 12, 13, 15];

async fn api(path: &str) -> Result<Value, String> {
   let response = get(path.to_owned()).await.map_err(|err| format!("Discord didn't answer ({err:?})"))?;
   if !(200..300).contains(&response.status) {
      return Err(format!("Discord said {} for {path}", response.status));
   }
   Value::parse(&response.body).ok_or_else(|| format!("{path} isn't JSON"))
}

async fn read_all_by_api() -> Result<(), String> {
   let options = Options::load();
   let blacklist = options
      .blacklisted_guild_ids
      .split(',')
      .map(str::trim)
      .filter(|id| !id.is_empty())
      .map(str::to_owned)
      .collect::<Vec<_>>();
   let guilds = api("/users/@me/guilds?limit=200")
      .await?
      .items()
      .iter()
      .filter_map(|guild| guild.get("id")?.text())
      .filter(|id| !blacklist.contains(id))
      .collect::<Vec<String>>();
   let mut states = Vec::new();
   let mut servers = 0usize;
   for guild in &guilds {
      let Ok(channels) = api(&format!("/guilds/{guild}/channels")).await else {
         continue;
      };
      let before = states.len();
      for channel in channels.items() {
         let kind = channel.get("type").and_then(|kind| kind.unsigned()).unwrap_or(99);
         let (Some(id), Some(last)) = (
            channel.get("id").and_then(|id| id.text()),
            channel.get("last_message_id").and_then(|id| id.text()),
         ) else {
            continue;
         };
         let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
         if READABLE.contains(&kind) && digits(&id) && digits(&last) {
            states.push(format!(r#"{{"channel_id":"{id}","message_id":"{last}","read_state_type":0}}"#));
         }
      }
      if states.len() > before {
         servers += 1;
      }
   }
   if states.is_empty() {
      toast("No unread servers");
      return Ok(());
   }
   for chunk in states.chunks(100) {
      let response = send(Write {
         method: WriteMethod::Post,
         path:   "/read-states/ack-bulk".to_owned(),
         body:   Some(format!(r#"{{"read_states":[{}]}}"#, chunk.join(","))),
      })
      .await
      .map_err(|err| format!("Discord didn't answer ({err:?})"))?;
      if !(200..300).contains(&response.status) {
         return Err(format!("Discord said {} to marking as read", response.status));
      }
   }
   let muted = if options.include_muted { "" } else { " (muted ones too: this Discord doesn't say which are muted)" };
   toast(&format!("Marked {} as read{muted}", plural(servers, "server")));
   Ok(())
}

struct ReadAll;

#[sunbird_sdk::plugin(
   platform: "desktop",
   grants: [discord_read, discord_write],
   settings: Options,
   description: "Adds a button under Home in the server list that marks every server as read (Desktop)",
   version: "1.2.0",
   author: "acasamit, toxin.zero",
)]
impl Plugin for ReadAll {
   async fn init() -> Result<(), String> {
      let node = Node::create(0, &look())?;
      match mount(Slot::ServerList.name(), &node) {
         Ok(mounted) => BUTTON.set(Some(mounted)),
         Err(err) => {
            write(
               Level::Info,
               &format!("read-all: no server list button: {}", err.name()),
            )
         },
      }
      Ok(())
   }

   async fn ui_event(_tag: u32, event: ui_handler::Event, _place: sunbird::plugin::types::Place) {
      if !matches!(event, ui_handler::Event::Press) || BUSY.replace(true) {
         return;
      }
      if let Err(err) = read_all().await {
         // rimalcord: no command layer on this Discord build, so the same thing over Discord's API
         write(Level::Info, &format!("read-all: {err}, marking as read over the API instead"));
         if let Err(err) = read_all_by_api().await {
            write(Level::Warn, &format!("read-all: {err}"));
            toast("Couldn't mark servers as read");
         }
      }
      BUSY.set(false);
   }
}
