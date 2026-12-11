//! rimalcord: Backup & Restore, like Vencord's. Export writes the settings (which plugins are on and how they're
//! set, the themes and the launcher's options) into one `RimalCord-settings-<date>.json` in Downloads and shows it;
//! Import reads such a file back and restarts Discord so everything is picked up. Import also takes a Vencord
//! (or classic RimalCord / Equicord) backup: plugins with the same name are switched on or off like there, and the
//! QuickCSS becomes a theme.

use std::{
   collections::BTreeMap,
   fs,
   path::{
      Path,
      PathBuf,
   },
   time::{
      SystemTime,
      UNIX_EPOCH,
   },
};

use serde_json::{
   Map,
   Value,
};

/// The files in RimalCord's folder that hold settings. Plugins themselves come back from the catalog.
const FILES: [&str; 5] = ["plugins.json", "themes.json", "storage.json", "native.json", "launcher.conf"];
/// Big enough for every setting, small enough that a wrong file is refused before it is read.
const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_THEME_BYTES: usize = 2 * 1024 * 1024;
const KIND: &str = "rimalcord-settings";

fn home() -> Option<PathBuf> {
   let state = phoenix_runtime::state()?;
   state.plugins_dir().parent().map(Path::to_path_buf)
}

fn downloads() -> PathBuf {
   let user = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
   match user {
      Some(user) if user.join("Downloads").is_dir() => user.join("Downloads"),
      Some(user) => user,
      None => std::env::temp_dir(),
   }
}

/// `2026-12-11` from the clock, without a date library.
fn today() -> String {
   let days = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
   // Howard Hinnant's civil_from_days
   let z = days + 719_468;
   let era = z.div_euclid(146_097);
   let doe = z - era * 146_097;
   let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
   let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
   let mp = (5 * doy + 2) / 153;
   let d = doy - (153 * mp + 2) / 5 + 1;
   let m = if mp < 10 { mp + 3 } else { mp - 9 };
   let y = yoe + era * 400 + i64::from(m <= 2);
   format!("{y:04}-{m:02}-{d:02}")
}

/// A theme file name we write back: no folders, only the kinds the themes tab takes.
fn safe_theme(name: &str) -> bool {
   !name.is_empty()
      && name.len() <= 120
      && !name.starts_with('.')
      && name.chars().all(|c| c.is_ascii_alphanumeric() || " ._-()".contains(c))
      && (name.ends_with(".css") || name.ends_with(".json"))
}

fn build(home: &Path) -> Value {
   let mut files = Map::new();
   for name in FILES {
      if let Ok(text) = fs::read_to_string(home.join(name)) {
         files.insert(name.to_owned(), Value::String(text));
      }
   }
   let mut themes = Map::new();
   if let Ok(dir) = fs::read_dir(home.join("themes")) {
      for entry in dir.flatten() {
         let name = entry.file_name().to_string_lossy().into_owned();
         if !safe_theme(&name) {
            continue;
         }
         if let Ok(text) = fs::read_to_string(entry.path())
            && text.len() <= MAX_THEME_BYTES
         {
            themes.insert(name, Value::String(text));
         }
      }
   }
   let mut root = Map::new();
   root.insert("kind".to_owned(), Value::String(KIND.to_owned()));
   root.insert("version".to_owned(), Value::from(1));
   root.insert("made".to_owned(), Value::String(today()));
   root.insert("files".to_owned(), Value::Object(files));
   root.insert("themes".to_owned(), Value::Object(themes));
   Value::Object(root)
}

fn export_now() -> Result<PathBuf, String> {
   let home = home().ok_or("RimalCord isn't running yet")?;
   let backup = build(&home);
   let text = serde_json::to_string_pretty(&backup).map_err(|err| err.to_string())?;
   let dir = downloads();
   let path = dir.join(format!("RimalCord-settings-{}.json", today()));
   fs::write(&path, text).map_err(|err| format!("Couldn't write {}: {err}", path.display()))?;
   Ok(path)
}

/// Writes the settings into Downloads and shows the folder.
pub(super) fn export() {
   std::thread::spawn(|| match export_now() {
      Ok(path) => {
         phoenix_ui_desktop::toast(&format!("Settings saved to {}", path.display()));
         if let Some(dir) = path.parent() {
            crate::gpui_theme::open_dir(dir);
         }
      },
      Err(err) => phoenix_ui_desktop::toast(&format!("Export failed: {err}")),
   });
}

/// What a backup file restores, checked before anything is written.
fn read_backup(path: &Path) -> Result<(BTreeMap<String, String>, BTreeMap<String, String>), String> {
   let size = fs::metadata(path).map_err(|err| err.to_string())?.len();
   if size > MAX_BYTES {
      return Err("that file is too big to be a RimalCord backup".to_owned());
   }
   let text = fs::read_to_string(path).map_err(|err| err.to_string())?;
   let root: Value = serde_json::from_str(&text).map_err(|_| "that isn't a RimalCord backup".to_owned())?;
   if root.get("kind").and_then(Value::as_str) != Some(KIND) {
      return Err("that isn't a RimalCord backup (made with Export)".to_owned());
   }
   let mut files = BTreeMap::new();
   if let Some(map) = root.get("files").and_then(Value::as_object) {
      for (name, value) in map {
         // only the known settings files, never a path
         if let (true, Some(text)) = (FILES.contains(&name.as_str()), value.as_str()) {
            if name.ends_with(".json") && serde_json::from_str::<Value>(text).is_err() {
               return Err(format!("{name} in the backup is broken"));
            }
            files.insert(name.clone(), text.to_owned());
         }
      }
   }
   let mut themes = BTreeMap::new();
   if let Some(map) = root.get("themes").and_then(Value::as_object) {
      for (name, value) in map {
         if let (true, Some(text)) = (safe_theme(name), value.as_str())
            && text.len() <= MAX_THEME_BYTES
         {
            themes.insert(name.clone(), text.to_owned());
         }
      }
   }
   if files.is_empty() && themes.is_empty() {
      return Err("the backup is empty".to_owned());
   }
   Ok((files, themes))
}

/// `MessageLogger`, `message-logger` and `message_logger` all become `messagelogger`.
fn plain(name: &str) -> String {
   name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase()
}

/// The plugins installed here, by their plain name.
fn installed(home: &Path) -> BTreeMap<String, String> {
   let mut found = BTreeMap::new();
   if let Ok(dir) = fs::read_dir(home.join("plugins")) {
      for entry in dir.flatten() {
         let path = entry.path();
         let wanted = path.extension().is_some_and(|ext| ext == "js" || ext == "wasm");
         if let (true, Some(stem)) = (wanted, path.file_stem().and_then(|stem| stem.to_str())) {
            found.insert(plain(stem), stem.to_owned());
         }
      }
   }
   found
}

/// A Vencord-style backup: `{ "settings": { "plugins": { "Name": { "enabled": true } } }, "quickCss": "..." }`.
fn import_vencord(home: &Path, root: &Value) -> Result<String, String> {
   let plugins = root
      .get("settings")
      .and_then(|settings| settings.get("plugins"))
      .and_then(Value::as_object)
      .ok_or("that isn't a Vencord backup either")?;
   let here = installed(home);
   let choices_path = home.join("plugins.json");
   let mut choices: Value = fs::read_to_string(&choices_path)
      .ok()
      .and_then(|text| serde_json::from_str(&text).ok())
      .filter(Value::is_object)
      .unwrap_or_else(|| Value::Object(Map::new()));
   let list = |choices: &Value, key: &str| -> Vec<String> {
      choices
         .get(key)
         .and_then(Value::as_array)
         .map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect())
         .unwrap_or_default()
   };
   let mut enabled = list(&choices, "enabled");
   let mut disabled = list(&choices, "disabled");
   let (mut on, mut off, mut missing) = (Vec::new(), 0usize, 0usize);
   for (name, plugin) in plugins {
      let Some(want) = plugin.get("enabled").and_then(Value::as_bool) else {
         continue;
      };
      let Some(ours) = here.get(&plain(name)) else {
         if want {
            missing += 1;
         }
         continue;
      };
      enabled.retain(|item| item != ours);
      disabled.retain(|item| item != ours);
      if want {
         enabled.push(ours.clone());
         on.push(ours.clone());
      } else {
         disabled.push(ours.clone());
         off += 1;
      }
   }
   if let Some(object) = choices.as_object_mut() {
      object.insert("enabled".to_owned(), Value::from(enabled));
      object.insert("disabled".to_owned(), Value::from(disabled));
   }
   let text = serde_json::to_string_pretty(&choices).map_err(|err| err.to_string())?;
   let tmp = home.join("plugins.json.import");
   fs::write(&tmp, text).map_err(|err| err.to_string())?;
   fs::rename(&tmp, &choices_path).map_err(|err| err.to_string())?;
   let mut css = false;
   if let Some(quick) = root.get("quickCss").and_then(Value::as_str).filter(|css| !css.trim().is_empty())
      && quick.len() <= MAX_THEME_BYTES
   {
      let dir = home.join("themes");
      fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
      fs::write(dir.join("vencord-quickcss.css"), quick).map_err(|err| err.to_string())?;
      css = true;
   }
   let mut summary = format!("Vencord backup: {} plugins on, {off} off", on.len());
   if missing > 0 {
      summary.push_str(&format!(", {missing} not on Phoenix (yet)"));
   }
   if css {
      summary.push_str(", QuickCSS saved as the theme vencord-quickcss.css");
   }
   Ok(summary)
}

fn import_now(path: &Path) -> Result<String, String> {
   let home = home().ok_or("RimalCord isn't running yet")?;
   // a Vencord / classic RimalCord backup has no "kind" but a "settings" object
   if fs::metadata(path).map_err(|err| err.to_string())?.len() <= MAX_BYTES
      && let Ok(text) = fs::read_to_string(path)
      && let Ok(root) = serde_json::from_str::<Value>(&text)
      && root.get("kind").is_none()
      && root.get("settings").is_some_and(Value::is_object)
   {
      return import_vencord(&home, &root);
   }
   let (files, themes) = read_backup(path)?;
   let count = files.len() + themes.len();
   for (name, text) in files {
      let target = home.join(&name);
      let tmp = home.join(format!("{name}.import"));
      fs::write(&tmp, text).map_err(|err| err.to_string())?;
      fs::rename(&tmp, &target).map_err(|err| err.to_string())?;
   }
   if !themes.is_empty() {
      let dir = home.join("themes");
      fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
      for (name, text) in themes {
         fs::write(dir.join(name), text).map_err(|err| err.to_string())?;
      }
   }
   Ok(format!("Restored {count} settings files"))
}

/// Asks for a backup file, restores it and restarts Discord.
pub(super) fn import() {
   std::thread::spawn(|| {
      let Some(path) = phoenix_ui_desktop::pick_path(&phoenix_ui_desktop::Pick::BACKUP) else {
         return;
      };
      match import_now(&path) {
         Ok(done) => {
            phoenix_ui_desktop::toast(&format!("{done}, restarting Discord..."));
            std::thread::sleep(std::time::Duration::from_millis(1500));
            crate::restart_after_update();
         },
         Err(err) => phoenix_ui_desktop::toast(&format!("Import failed: {err}")),
      }
   });
}
