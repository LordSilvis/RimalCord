//! The Sunbird page shell: the content column, the hero card, the tab bar,
//! and the toolbar shared by the plugins and catalog tabs.

use std::{
   collections::HashSet,
   ffi::c_void,
};

use phoenix_runtime::{
   PluginInfo,
   update,
};

use super::{
   Action,
   BtnSize,
   BtnVariant,
   Builder,
   RELEASE,
   RawAnyElement,
   RawDiv,
   SELECT_FN_VTBL,
   Tab,
   UiState,
   W_FULL,
   catalog,
   chrome,
   general,
   gpui_px,
   native_select,
   plugins,
   register_action,
   themes,
};
use crate::modal::PageField;

/// Draws the whole page into `sret`, centred in Discord's settings pane.
pub(super) fn render(
   b: &Builder,
   ui: &UiState,
   all: &[PluginInfo],
   sret: *mut RawAnyElement,
   window: *mut c_void,
   app: *mut c_void,
) {
   const ALIGN_CENTER: u8 = 4;
   let mut page = b.v_stack(0.0);
   b.style_div(&mut page, |s| {
      s.length(s.at.size[0], W_FULL);
      s.set(s.at.align_items, ALIGN_CENTER);
   });
   let mut column = b.v_stack(14.0);
   b.style_div(&mut column, |s| {
      s.length(s.at.size[0], W_FULL);
      s.length(s.at.max_size[0], gpui_px(chrome::CONTENT_WIDTH));
   });

   // the pictures need the live App, which only this render has
   column = b.push_div(column, super::with_app(app, || rimals_card(b)));
   column = b.push_div(column, super::with_app(app, || support_card(b)));
   column = b.push_div(column, hero(b, all));
   if !crate::settings::has_sidebar_pages() {
      column = b.push_div(column, tabs(b, ui));
      column = b.push_div(column, b.divider());
   }

   column = match ui.tab {
      Tab::Plugins => {
         let search = crate::modal::search_field(app, window);
         plugins::render_tab(b, column, all, ui, search)
      },
      Tab::Catalog => {
         let search = crate::modal::search_field(app, window);
         let installed: HashSet<String> = all.iter().map(|plugin| plugin.name.clone()).collect();
         catalog::render_tab(b, column, &installed, ui, search)
      },
      Tab::Themes => themes::render_tab(b, column),
      Tab::General => general::render_tab(b, column),
      Tab::Updater => b.push_div(column, general::updater_card(b)),
   };

   page = b.push_div(page, column);
   b.write_any(page, sret);
}

/// rimalcord: the Rimals card from the classic version: the blue block city behind it, the old R on the right,
/// big white text, and "Open rimals.wtf" under a thin line.
fn rimals_card(b: &Builder) -> RawDiv {
   city_card(
      b,
      (0.561, 0.5),
      [
         ("Rimals", 26.0, Some(900.0)),
         ("Thanks for using RimalCord!", 16.0, Some(700.0)),
         ("Updates, themes, help and the new plugins are on rimals.wtf.", 14.0, None),
      ],
      "r.png",
      "Open rimals.wtf",
      Action::JoinServer,
   )
}

/// rimalcord: "Support the Project" like Vencord's donate card, in Rimals green, opening the tip page.
fn support_card(b: &Builder) -> RawDiv {
   city_card(
      b,
      (0.41, 0.36),
      [
         ("Support the Project", 22.0, Some(900.0)),
         ("Please consider supporting RimalCord with a tip!", 15.0, Some(700.0)),
         ("Servers, domains and builds cost money. Every tip keeps RimalCord free.", 14.0, None),
      ],
      "card/plugins.png",
      "\u{2665} Donate",
      Action::OpenTip,
   )
}

/// A card in the old roblox look: `hue` as the colour, the block city behind it, a picture on the right
/// and a button line under a thin rule.
fn city_card(
   b: &Builder,
   (hue, light): (f32, f32),
   lines: [(&str, f32, Option<f32>); 3],
   picture: &str,
   button: &str,
   action: Action,
) -> RawDiv {
   let fill: [f32; 4] = [hue, 1.0, light, 1.0];
   let shade: [f32; 4] = [hue, 1.0, light, 0.55];
   const WHITE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
   const SOFT: [f32; 4] = [0.0, 0.0, 1.0, 0.9];
   const LINE: [f32; 4] = [0.0, 0.0, 1.0, 0.45];
   const OVERFLOW_HIDDEN: u8 = 2;
   const SITE: &str = "https://www.rimals.wtf/api/rimalcord/";
   let mut card = b.v_stack(10.0);
   b.style_div(&mut card, |s| {
      s.solid_background(fill);
      s.lengths(&s.at.corner_radii, gpui_px(6.0));
      s.lengths(&s.at.padding, gpui_px(18.0));
      s.set(s.at.overflow_x, OVERFLOW_HIDDEN);
      s.set(s.at.overflow_y, OVERFLOW_HIDDEN);
   });
   // the city, stretched over the whole card, with the blue laid over it so the text stays readable
   if let Some(mut city) = super::image_any(&format!("{SITE}city.jpg"), chrome::CONTENT_WIDTH, chrome::CONTENT_WIDTH / 5.0, 0.0) {
      let mut back = b.raw_div();
      b.style_div(&mut back, |s| {
         s.set(s.at.position, super::POSITION_ABSOLUTE);
         s.lengths(&s.at.inset, gpui_px(0.0));
      });
      if b.push_any(&mut back, &mut city) {
         card = b.push_div(card, back);
         let mut tint = b.raw_div();
         b.style_div(&mut tint, |s| {
            s.set(s.at.position, super::POSITION_ABSOLUTE);
            s.lengths(&s.at.inset, gpui_px(0.0));
            s.solid_background(shade);
         });
         card = b.push_div(card, tint);
      }
   }
   let mut top = b.h_row(16.0, true);
   let mut text = b.v_stack(4.0);
   for (i, (line, size, weight)) in lines.into_iter().enumerate() {
      let color = if i == 2 { SOFT } else { WHITE };
      let el = match weight {
         Some(w) => b.text_line_weighted(line, color, size, Some(w)),
         None => b.text_line(line, color, size),
      };
      if let Some(el) = el {
         text = b.push_div(text, el);
      }
   }
   top = b.push_div(top, text);
   if let Some(mut r) = super::image_any(&format!("{SITE}{picture}"), 84.0, 84.0, 0.0) {
      let _ = b.push_any(&mut top, &mut r);
   }
   card = b.push_div(card, top);
   let mut line = b.raw_div();
   b.style_div(&mut line, |s| {
      s.length(s.at.size[0], W_FULL);
      s.lengths(&s.at.border_widths, gpui_px(0.0));
      s.length(s.at.border_widths[2], gpui_px(1.0));
      s.hsla(s.at.border_color, LINE);
   });
   card = b.push_div(card, line);
   if let Some(open) = b.text_line_weighted(button, WHITE, 15.0, Some(800.0)) {
      let mut row = b.h_row(0.0, false);
      b.style_div(&mut row, |s| s.set(s.at.justify_content, 4));
      row = b.push_div(row, open);
      card = b.push_div(card, row);
   }
   b.clickable(card, action)
}

/// The one card above every tab: which Sunbird this is, what state it is in,
/// and the two actions that matter everywhere.
fn hero(b: &Builder, all: &[PluginInfo]) -> RawDiv {
   let total = all.len();
   let enabled = all.iter().filter(|plugin| plugin.state.is_on()).count();
   let counts = if total == 0 {
      format!("v{RELEASE} · No plugins installed yet")
   } else {
      format!("v{RELEASE} · {enabled} of {total} plugins on")
   };

   let mut hero = b.card(10.0, 18.0, 12.0, 0.24);
   let mut top = b.h_row(16.0, true);
   let mut names = b.v_stack(4.0);
   // The styled lines need optional symbols; a build without them still names
   // Sunbird and its version through the required text block.
   match (
      b.text_line_weighted("RimalCord", b.theme.text, 24.0, Some(600.0)),
      b.text_line(&counts, b.theme.muted, 14.0),
   ) {
      (Some(title), Some(sub)) => {
         names = b.push_div(names, title);
         names = b.push_div(names, sub);
      },
      _ => names = b.push_div(names, b.text_block("RimalCord", &counts)),
   }
   top = b.push_div(top, names);

   let mut actions = b.h_row(8.0, false);
   actions = b.push_button(
      actions,
      "sunbird-header-reload",
      "Reload All",
      BtnVariant::Secondary,
      BtnSize::Medium,
      Action::ReloadAll,
   );
   actions = b.push_button(
      actions,
      "sunbird-header-devtools",
      "DevTools",
      BtnVariant::Secondary,
      BtnSize::Medium,
      Action::OpenDevTools,
   );
   top = b.push_div(top, actions);
   hero = b.push_div(hero, top);

   // What is wrong or waiting. A healthy, current build shows no chips.
   let mut chips = b.h_row(8.0, false);
   let mut shown = false;
   let failed = crate::health::snapshot().feature_failures().len();
   if failed > 0 {
      let plural = if failed == 1 { "patch" } else { "patches" };
      let label = format!("{failed} {plural} off on this Discord build");
      if let Some(chip) = b.chip(&label, b.theme.danger, 0.16) {
         chips = b.push_div(chips, chip);
         shown = true;
      }
   }
   if crate::safe_mode::reason().is_some()
      && let Some(chip) = b.chip("Safe mode: plugins off", b.theme.danger, 0.16)
   {
      chips = b.push_div(chips, chip);
      shown = true;
   }
   if let Some(found) = update::found()
      && let Some(chip) = b.chip(
         if crate::update_is_staged(&found) {
            "Restart to apply"
         } else {
            "Update available"
         },
         b.theme.positive,
         0.16,
      )
   {
      chips = b.push_div(chips, chip);
      shown = true;
   }
   if !shown {
      return hero;
   }
   b.push_div(hero, chips)
}

/// The tab row shown when the native sidebar cannot host Sunbird's pages.
fn tabs(b: &Builder, ui: &UiState) -> RawDiv {
   let mut bar = b.h_row(8.0, false);
   for tab in Tab::ALL.into_iter().filter(|tab| tab.shown()) {
      let variant = if ui.tab == tab {
         BtnVariant::Primary
      } else {
         BtnVariant::Secondary
      };
      bar = b.push_button(
         bar,
         tab.id(),
         tab.title(),
         variant,
         BtnSize::Small,
         Action::SetTab(tab),
      );
   }
   bar
}

/// A dropdown above the grid: its label, whether its menu shows, and each
/// option with whether it is the chosen one.
pub(super) struct Dropdown {
   pub(super) label:   &'static str,
   pub(super) open:    bool,
   pub(super) toggle:  Action,
   pub(super) options: Vec<(&'static str, bool, Action)>,
}

/// The toolbar: search, then the filter picker with `actions` beside it.
/// Returns what the search box holds.
pub(super) fn toolbar(
   b: &Builder,
   root: RawDiv,
   search: Option<PageField>,
   dropdown: &Dropdown,
   actions: RawDiv,
) -> (RawDiv, String) {
   let mut bar = b.card(10.0, 12.0, 10.0, 0.22);
   let mut query = String::new();
   if let Some(mut field) = search {
      let mut wrap = b.raw_div();
      b.style_div(&mut wrap, |s| s.length(s.at.size[0], W_FULL));
      if b.push_any(&mut wrap, &mut field.element) {
         bar = b.push_div(bar, wrap);
         query = field.text;
      }
   }

   let mut row = b.h_row(10.0, true);
   // Discord's own select, where this build has one.
   let mut native = false;
   let names: Vec<&str> = dropdown.options.iter().map(|&(label, ..)| label).collect();
   let chosen = dropdown.options.iter().position(|&(_, chosen, _)| chosen);
   let choose = register_action(Action::Choose(
      dropdown
         .options
         .iter()
         .map(|(.., action)| action.clone())
         .collect(),
   ));
   let id = match dropdown.toggle {
      Action::ToggleCatalogFilterMenu => "sunbird-catalog-filter",
      _ => "sunbird-plugin-filter",
   };
   if b.sym.div_push_any.is_some()
      && let Some(mut select) = native_select(id, &names, chosen, &raw const SELECT_FN_VTBL, choose)
   {
      let mut wrap = b.raw_div();
      b.style_div(&mut wrap, |s| s.length(s.at.size[0], gpui_px(190.0)));
      if b.push_any(&mut wrap, &mut select) {
         row = b.push_div(row, wrap);
         native = true;
      }
   }
   let menu = if native {
      None
   } else {
      let labels: Vec<(&str, bool)> = dropdown
         .options
         .iter()
         .map(|&(label, chosen, _)| (label, chosen))
         .collect();
      let (mut picker, picker_menu) =
         b.dropdown(dropdown.label, dropdown.open, &labels, false, |div, at| {
            let action = at.map_or_else(
               || dropdown.toggle.clone(),
               |at| dropdown.options[at].2.clone(),
            );
            b.clickable(div, action)
         });
      b.style_div(&mut picker, |s| s.length(s.at.size[0], gpui_px(190.0)));
      row = b.push_div(row, picker);
      picker_menu
   };
   row = b.push_div(row, actions);
   bar = b.push_div(bar, row);

   if let Some(mut menu) = menu {
      b.style_div(&mut menu, |s| s.length(s.at.size[0], gpui_px(190.0)));
      bar = b.push_div(bar, menu);
   }
   (b.push_div(root, bar), query)
}
