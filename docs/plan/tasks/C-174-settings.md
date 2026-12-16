---
id: C-174
title: "Settings by what the player is trying to do: eight sections that fit a screen, the HP and mana lines on rulers, search, and where each value comes from"
tier: B
size: L
wave: 33
depends: [C-173]
crate: ui
touches:
  - ui/src/settings/Settings.svelte, Section.svelte, Ruler.svelte (new)
  - ui/src/lib/settings.ts, ui/tests/settings.test.ts
  - crates/wayfarer-settings/src/lib.rs (`Setting::section`, `Section`), crates/wayfarer-proto/src/lib.rs
  - docs/web-ui.md ("The settings"), docs/plan/04-settings.md (the sections)
---

## Goal

The settings are the same 51, in the same three files, checked and saved the same way. What
changes is finding one: they are grouped by what the player wants to do, each group fits the
screen, the lines that must stay in order sit on one ruler, and a search reaches all of them.

John (2026-12-16): "I think we could tackle fixing up the Settings view which currently is
kind of a big long mess that requires a lot of scrolling and hunting". Of the mock-up:
"settings look good".

## Inputs

- `docs/plan/11-modern-ui.md` "Settings"; `docs/plan/04-settings.md`.
- `ui-mockups/settings.png`, `settings-search.png`.
- `crates/wayfarer-settings/src/lib.rs` (`CATALOGUE`, `Group`, `Tier`),
  `ui/src/SettingsPanel.svelte`, `ui/src/lib/settings.ts`, `docs/web-ui.md` "The settings"
  (which file, saving, reset, the attack and area spell lists, collect items, the monster
  rules).

## Behaviour

- **Sections**, each one screen at 1440 by 900 with All shown: Staying alive; Fighting;
  Healing and blessings; Boss fights; Party; Coins and items; Travel and the bot; Monster
  rules. Every setting of the catalogue is in exactly one. The lists kept with the bot sit
  where they belong: the attack spell and area spell under Fighting, collect items under
  Coins and items, the monster rules as their own section (today's list and its controls).
- **Rulers.** The HP lines (`health.hangup_below_hp`, `flee_below_hp`, `rest_below_hp`,
  `rest_until_hp`, and the two heal lines of `spells`) are marks on one bar from 0 to 100%,
  dragged or typed, and cannot be dragged past each other where the brain enforces an order:
  the order is shown before it is broken. The mana lines (`health.rest_mana_below`,
  `rest_mana_until`, `spells.attack_mana_above`, `area_mana_above`, `bless_mana_above`) the
  same under Fighting. A line that is off is shown off, not at zero.
- **A summary in words** heads each section, from the values in force: "Rests below 40% until
  85%. Flees at 25%. Hangs up at 10%."
- **Search** across every section, by label, help text and key; the results say which section
  each is in and can be changed in place.
- **Essentials or All** (All by default, as today); **only what's set here** shows the values
  the chosen file sets.
- **Which file** (this character, this server, my defaults) and where a value comes from
  (default, class and style, my defaults, this server, this character) as a badge on each,
  with **reset** on one the file sets: as today.
- **Saving, refusals and reloads** exactly as today (`docs/web-ui.md`).
- It opens as a full view from the bar's menu, `Alt+T`, and "Settings…" in a pane's `⋯`, on
  that character; the character can be changed at its top.

## Design notes

- A setting's section is declared with it in `CATALOGUE` (`Setting::section`), sent with the
  form, and a test holds that each has one. The TOML tables and keys do not change: no file
  on anyone's disk moves.
- Today's `SettingsPanel.svelte` stays for today's page.

## Done when

- `crates/wayfarer-settings`: every setting has a section; the sections' sizes are printed by
  the test and none is over 12.
- `ui/tests/settings.test.ts`: the ruler refuses a crossing; the summary's words for a set of
  values; search finds by label, help and key; "only what's set here"; a reset.
- Screenshots of each section beside the two mock-ups; `docs/web-ui.md` and `04-settings.md`
  say where each setting is.

## Tests

As above; the Rust checks and `npm run check`.

## Notes for the agent

- The mock-up shows one section and a search. For the other seven, follow its pattern; where
  a setting fits two sections, put it where a player in trouble would look first.
