// The settings view's numbers: the brain's `settings` answer, and how its rows are checked
// before they are sent back (the brain checks them again, with the HP lines in order).

import type { Blessings, PartyStatus, SettingChange, SettingRow, SettingValue, ToClient } from "../proto";

export type SettingsMessage = Extract<ToClient, { type: "settings" }>;

/** The layers the player edits, most specific first. */
export const LAYERS: { id: "character" | "server" | "mine"; label: string; title: string }[] = [
  { id: "character", label: "this character", title: "Only for this character" },
  { id: "server", label: "this server", title: "For every character on this game server" },
  { id: "mine", label: "my defaults", title: "For all characters" },
];

/** A value as text (`35`, `on`, `medium`). */
export function show(v: SettingValue): string {
  return typeof v === "boolean" ? (v ? "on" : "off") : String(v);
}

/** The words for where a value comes from, for the badge. */
export function sourceLabel(source: string): string {
  switch (source) {
    case "default":
      return "default";
    case "preset":
      return "class & style";
    case "mine":
      return "my defaults";
    case "server":
      return "this server";
    case "character":
      return "this character";
    default:
      return source;
  }
}

/**
 * The change that sets `row` to what a number box holds: `undefined` for text that is not a
 * whole number in the setting's range (the box is left for the player to mend).
 */
export function numberChange(row: SettingRow, text: string): SettingChange | undefined {
  if (row.kind.kind !== "int" || !/^-?\d+$/.test(text.trim())) return undefined;
  const n = Number(text.trim());
  if (n < row.kind.min || n > row.kind.max) return undefined;
  return { key: row.key, value: n };
}

/** The change that takes `row` out of the layer's file, so the layer below shows through. */
export function resetChange(row: SettingRow): SettingChange {
  return { key: row.key };
}

/** Whether the layer's own file sets `row`. */
export function isOwn(row: SettingRow): boolean {
  return row.own !== undefined;
}

// ---------------------------------------------------------------------------------------------
// The settings view (C-174, docs/web-ui.md "The settings"): the same rows, by what the player
// is trying to do. A row's section comes with it from the brain (`Setting::section` in the
// catalogue); the lines that must stay in order sit on rulers; a summary in words heads each
// section; a search reaches every row.

/** The view's sections, in its order. `monster_rules` holds no setting of the catalogue: it is
 * the monster rules list kept with the bot. */
export type SectionId = "staying_alive" | "fighting" | "healing" | "boss_fights" | "party" | "coins" | "travel" | "monster_rules";

export const SECTIONS: { id: SectionId; label: string; blurb: string }[] = [
  { id: "staying_alive", label: "Staying alive", blurb: "When to rest, when to run and when to hang up" },
  { id: "fighting", label: "Fighting", blurb: "How a fight starts, the spells it is fought with and the mana they may spend" },
  { id: "healing", label: "Healing and blessings", blurb: "Heals on itself, and the blessings it keeps up" },
  { id: "boss_fights", label: "Boss fights", blurb: "Boss fight mode's own lines (the skull on the pane)" },
  { id: "party", label: "Party", blurb: "Its place in the party, healing members, and how long the leader waits" },
  { id: "coins", label: "Coins and items", blurb: "What it picks up, how much it carries and where it leaves coins" },
  { id: "travel", label: "Travel and the bot", blurb: "Loops, hidden exits, and entering and leaving the realm" },
  { id: "monster_rules", label: "Monster rules", blurb: "What the bot does about a monster, by name: the defaults and yours" },
];

/** A row's section by its group, for a brain older than the sections (which sends none). */
const SECTION_BY_GROUP: Record<string, SectionId> = {
  health: "staying_alive",
  combat: "fighting",
  spells: "fighting",
  movement: "travel",
  bot: "travel",
  cash: "coins",
  party: "party",
};

/** The section a row is shown in. */
export function sectionOf(row: SettingRow): SectionId {
  const s = row.section as SectionId;
  if (SECTIONS.some((x) => x.id === s)) return s;
  return SECTION_BY_GROUP[row.group] ?? "travel";
}

export function sectionLabel(id: SectionId): string {
  return SECTIONS.find((s) => s.id === id)?.label ?? id;
}

/** The value a control shows: what the chosen file sets, or, where it sets none, the value in
 * force. */
export function current(row: SettingRow): SettingValue {
  return row.own ?? row.value;
}

/** Essentials (the essential tier alone) or All. */
export type Shown = "essentials" | "all";

/** Which rows show: by tier, and only those the chosen file sets when `onlySet`. */
export function visible(row: SettingRow, shown: Shown, onlySet: boolean): boolean {
  if (shown === "essentials" && row.tier !== "essential") return false;
  return !onlySet || isOwn(row);
}

/** The rows of a section that show, in the catalogue's order. */
export function sectionRows(rows: SettingRow[], section: SectionId, shown: Shown, onlySet: boolean): SettingRow[] {
  return rows.filter((r) => sectionOf(r) === section && visible(r, shown, onlySet));
}

/** For the section list: how many rows each section holds (of those that show) and how many the
 * chosen file sets. */
export function sectionCounts(rows: SettingRow[], shown: Shown, onlySet: boolean): Record<SectionId, { rows: number; set: number }> {
  const out = Object.fromEntries(SECTIONS.map((s) => [s.id, { rows: 0, set: 0 }])) as Record<SectionId, { rows: number; set: number }>;
  for (const r of rows) {
    if (!visible(r, shown, onlySet)) continue;
    const c = out[sectionOf(r)];
    c.rows += 1;
    if (isOwn(r)) c.set += 1;
  }
  return out;
}

/** A thing the search finds that is not a row of the catalogue: the lists kept with the bot. */
export interface Extra {
  id: "attack_spell" | "area_spell" | "collect_items" | "monster_rules";
  label: string;
  help: string;
  section: SectionId;
}

export const EXTRAS: Extra[] = [
  {
    id: "attack_spell",
    label: "Attack spell",
    help: "The attack spell this character fights with, in every mode: auto casts the strongest it can pay for. Pick one a monster does not resist (no fire at a greater hellion), and back to auto after. Kept with the bot, not in a settings file.",
    section: "fighting",
  },
  {
    id: "area_spell",
    label: "Area spell",
    help: "The area spell this character opens on a room of enough monsters with: auto casts the strongest it can pay for. Kept with the bot, not in a settings file.",
    section: "fighting",
  },
  {
    id: "collect_items",
    label: "Collect items",
    help: "Items this character picks up off the floor where it stands, out of a fight, until it carries as many as the count: quest items, rings to hand out. The ones it wears do not count. Names are the game's (checked: a misspelt one is refused). Kept with the bot, not in a settings file.",
    section: "coins",
  },
  {
    id: "monster_rules",
    label: "Monster rules",
    help: "What the bot does about a monster, by name: ignore, avoid or attack first; the defaults (every boss seen) and yours. Kept with the bot, not in a settings file.",
    section: "monster_rules",
  },
];

/** Whether `text` (a label, help or key) holds every word of the query, in any case. */
function matches(query: string, ...texts: string[]): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return false;
  const hay = texts.join(" ").toLowerCase();
  return words.every((w) => hay.includes(w));
}

/** The search across every section: the rows whose label, help or key hold every word of the
 * query, in the sections' order (and the catalogue's within one), and the lists kept with the
 * bot whose name or help do. Essentials and "only what's set here" still apply. */
export function searchRows(
  rows: SettingRow[],
  query: string,
  shown: Shown = "all",
  onlySet = false,
): { rows: SettingRow[]; extras: Extra[] } {
  const found = rows.filter((r) => visible(r, shown, onlySet) && matches(query, r.label, r.help, r.key));
  const order = (id: SectionId) => SECTIONS.findIndex((s) => s.id === id);
  // Array.prototype.sort is stable, so the catalogue's order holds inside a section.
  found.sort((a, b) => order(sectionOf(a)) - order(sectionOf(b)));
  const extras = onlySet ? [] : EXTRAS.filter((e) => matches(query, e.label, e.help, e.id));
  return { rows: found, extras };
}

// --- Rulers ----------------------------------------------------------------------------------

/** A line on a ruler: a whole-number setting in per cent. */
export interface RulerLine {
  key: string;
  /** The words on its mark (`flee`, `rest below`). */
  short: string;
  /** Above or below the bar, so marks close together do not cover each other. */
  side: "above" | "below";
  /** The state token the mark is drawn in. */
  tone: "danger" | "warning" | "resting" | "good" | "mana" | "exp";
}

export interface Ruler {
  id: "hp" | "mana";
  title: string;
  note: string;
  lines: RulerLine[];
}

/** The HP lines, from dead to full. */
export const HP_RULER: Ruler = {
  id: "hp",
  title: "HP, from dead to full",
  note: "Flee, rest below and rest until stay in this order; the marks will not cross",
  lines: [
    { key: "health.hangup_below_hp", short: "hang up", side: "above", tone: "danger" },
    { key: "health.flee_below_hp", short: "flee", side: "below", tone: "warning" },
    { key: "spells.heal_in_combat_below_hp", short: "heal in a fight", side: "above", tone: "good" },
    { key: "health.rest_below_hp", short: "rest below", side: "below", tone: "resting" },
    { key: "spells.heal_resting_below_hp", short: "heal resting", side: "above", tone: "good" },
    { key: "health.rest_until_hp", short: "rest until", side: "below", tone: "good" },
  ],
};

/** The mana lines, from empty to full. */
export const MANA_RULER: Ruler = {
  id: "mana",
  title: "Mana, from empty to full",
  note: "It casts above each line; rest for mana is off at 0",
  lines: [
    { key: "spells.attack_mana_above", short: "attack", side: "above", tone: "mana" },
    { key: "spells.bless_mana_above", short: "bless", side: "below", tone: "exp" },
    { key: "spells.area_mana_above", short: "area", side: "above", tone: "mana" },
    { key: "health.rest_mana_below", short: "rest below", side: "below", tone: "resting" },
    { key: "health.rest_mana_until", short: "rest until", side: "below", tone: "good" },
  ],
};

/** The rulers each section shows: those holding one of its settings. */
export const SECTION_RULERS: Partial<Record<SectionId, Ruler[]>> = {
  staying_alive: [HP_RULER],
  fighting: [MANA_RULER],
  healing: [HP_RULER, MANA_RULER],
};

/** The orders the brain enforces (`check_order` in wayfarer-settings): the lower line under
 * the upper one, strictly or not. A save that breaks one is refused there. */
export const ORDERS: { lower: string; upper: string; strict: boolean }[] = [
  { lower: "health.flee_below_hp", upper: "health.rest_below_hp", strict: true },
  { lower: "health.rest_below_hp", upper: "health.rest_until_hp", strict: false },
];

/** The whole-number values in force, by key: what the brain's order check reads. */
export function intValues(rows: SettingRow[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const r of rows) if (typeof r.value === "number") out[r.key] = r.value;
  return out;
}

/** How specific a layer is: a value from a more specific one wins. */
const RANK: Record<string, number> = { default: 0, preset: 1, mine: 2, server: 3, character: 4 };

/** Whether setting `row` in the file of `layer` changes the value in force: not when a more
 * specific file sets it. */
export function takesEffect(row: SettingRow, layer: string): boolean {
  return (RANK[row.source] ?? 0) <= (RANK[layer] ?? 4);
}

/**
 * Why `key` cannot be `value` with the other lines as they are in force, or `undefined` when it
 * can: a line of an enforced order that would meet or pass its neighbour. Said before the save,
 * so the order is shown before it is broken. A change to a file that a more specific one
 * overrides (`layer`) moves nothing in force, so it crosses nothing.
 */
export function crossing(rows: SettingRow[], key: string, value: number, layer = "character"): string | undefined {
  const row = rows.find((r) => r.key === key);
  if (row && !takesEffect(row, layer)) return undefined;
  const values = intValues(rows);
  const label = (k: string) => rows.find((r) => r.key === k)?.label ?? k;
  for (const o of ORDERS) {
    if (o.lower === key && o.upper in values) {
      const up = values[o.upper];
      if (o.strict ? value >= up : value > up)
        return `${label(key)} must stay ${o.strict ? "under" : "at or under"} ${label(o.upper)} (${up}%)`;
    }
    if (o.upper === key && o.lower in values) {
      const low = values[o.lower];
      if (o.strict ? value <= low : value < low)
        return `${label(key)} must stay ${o.strict ? "over" : "at or over"} ${label(o.lower)} (${low}%)`;
    }
  }
  return undefined;
}

/** The range a mark may be dragged over: its own range, narrowed by the lines it may not
 * cross. */
export function markLimits(rows: SettingRow[], key: string, layer = "character"): { min: number; max: number } {
  const row = rows.find((r) => r.key === key);
  let min = row?.kind.kind === "int" ? row.kind.min : 0;
  let max = row?.kind.kind === "int" ? row.kind.max : 100;
  if (row && !takesEffect(row, layer)) return { min, max };
  const values = intValues(rows);
  for (const o of ORDERS) {
    if (o.lower === key && o.upper in values) max = Math.min(max, values[o.upper] - (o.strict ? 1 : 0));
    if (o.upper === key && o.lower in values) min = Math.max(min, values[o.lower] + (o.strict ? 1 : 0));
  }
  return { min, max: Math.max(min, max) };
}

/** Where a dragged mark lands: the per cent under the pointer, kept inside its limits. */
export function dragTo(rows: SettingRow[], key: string, fraction: number, layer = "character"): number {
  const { min, max } = markLimits(rows, key, layer);
  return Math.max(min, Math.min(max, Math.round(fraction * 100)));
}

/** Whether a line is off (drawn off, not at zero), and why. */
export function lineOff(rows: SettingRow[], key: string): string | undefined {
  const v = (k: string) => {
    const r = rows.find((x) => x.key === k);
    return r ? current(r) : undefined;
  };
  switch (key) {
    case "health.hangup_below_hp":
      return v("health.hangup") === false ? "hanging up is off" : undefined;
    case "spells.heal_in_combat_below_hp":
      return v("spells.heal") === "off" ? "healing spells are off" : undefined;
    case "spells.heal_resting_below_hp":
      return v("spells.heal") === "off" ? "healing spells are off" : v(key) === 0 ? "off at 0" : undefined;
    case "spells.attack_mana_above":
      return v("spells.attack") === "off" ? "attack spells are off" : undefined;
    case "spells.area_mana_above":
      return v("spells.area") === "off" ? "area spells are off" : undefined;
    case "health.rest_mana_below":
      return v(key) === 0 ? "off at 0" : undefined;
    case "health.rest_mana_until":
      return v("health.rest_mana_below") === 0 ? "rest for mana is off" : undefined;
    default:
      return undefined;
  }
}

/** The change a click on a stepper's − or + makes: one step, kept in range; `undefined` at the
 * end of the range. */
export function stepChange(row: SettingRow, by: number): SettingChange | undefined {
  const v = current(row);
  if (row.kind.kind !== "int" || typeof v !== "number") return undefined;
  const n = Math.max(row.kind.min, Math.min(row.kind.max, v + by));
  return n === v ? undefined : { key: row.key, value: n };
}

// --- The summary in words ----------------------------------------------------------------------

/** The values in force, by key (the character's, whichever file is being edited). */
function inForce(rows: SettingRow[]): Map<string, SettingValue> {
  return new Map(rows.map((r) => [r.key, r.value]));
}

const plural = (n: number, one: string, many = one + "s") => `${n} ${n === 1 ? one : many}`;
const limit = (n: number, what: string) => (n === 0 ? "no limit" : `at most ${what}`);

/**
 * A section in a few plain sentences, from the values in force: "Rests below 40% until 85%.
 * Flees below 25% through up to 6 rooms. Hangs up below 10%." A sentence whose settings the
 * brain did not send is left out.
 */
export function sectionSummary(section: SectionId, rows: SettingRow[], extra: { collect?: number; rules?: number } = {}): string[] {
  const v = inForce(rows);
  const n = (k: string) => (typeof v.get(k) === "number" ? (v.get(k) as number) : undefined);
  const b = (k: string) => (typeof v.get(k) === "boolean" ? (v.get(k) as boolean) : undefined);
  const w = (k: string) => (typeof v.get(k) === "string" ? (v.get(k) as string) : undefined);
  const out: string[] = [];
  const say = (ok: boolean, text: () => string) => {
    if (ok) out.push(text());
  };
  switch (section) {
    case "staying_alive": {
      const [below, until, flee, rooms, hang] = [
        n("health.rest_below_hp"),
        n("health.rest_until_hp"),
        n("health.flee_below_hp"),
        n("health.flee_rooms"),
        n("health.hangup_below_hp"),
      ];
      say(below !== undefined && until !== undefined, () =>
        `Rests below ${below}% until ${until}%, ${b("health.rest_quiet_room") ? "in a quiet room nearby" : "where it stands"}.`,
      );
      say(flee !== undefined, () => `Flees below ${flee}%${rooms !== undefined ? ` through up to ${plural(rooms, "room")}` : ""}.`);
      if (b("health.hangup") === false) out.push("Never hangs up.");
      else say(hang !== undefined, () => `Hangs up below ${hang}%.`);
      say(w("bot.style") !== undefined, () => `Plays ${w("bot.style")}.`);
      break;
    }
    case "fighting": {
      const cmd = w("combat.attack_command");
      const sneak = b("movement.sneak");
      say(cmd !== undefined, () =>
        `Attacks with “${cmd}”${sneak ? (b("combat.backstab") ? ", sneaking and opening with a backstab" : ", sneaking") : ""}.`,
      );
      if (w("spells.attack") === "off") out.push("Weapons only: no attack spells.");
      else
        say(n("spells.attack_mana_above") !== undefined, () => {
          const most = n("spells.max_casts_per_monster") ?? 0;
          return `Casts attack spells while mana is above ${n("spells.attack_mana_above")}%${most ? `, at most ${plural(most, "cast")} at one monster` : ""}.`;
        });
      if (w("spells.area") === "off") out.push("No area spells.");
      else
        say(n("spells.area_min_monsters") !== undefined && n("spells.area_mana_above") !== undefined, () => {
          const most = n("spells.area_max_casts") ?? 0;
          return `Area spells on ${n("spells.area_min_monsters")} or more monsters while mana is above ${n("spells.area_mana_above")}%${most ? `, at most ${plural(most, "cast")} a fight` : ""}.`;
        });
      const rm = n("health.rest_mana_below");
      if (rm === 0) out.push("Never rests for mana.");
      else say(rm !== undefined, () => `Rests for mana below ${rm}% until ${n("health.rest_mana_until")}%.`);
      break;
    }
    case "healing": {
      if (w("spells.heal") === "off") out.push("Casts no heals on itself: it only rests.");
      else {
        const fight = n("spells.heal_in_combat_below_hp");
        const rest = n("spells.heal_resting_below_hp");
        say(fight !== undefined, () => `Heals itself in a fight below ${fight}%${rest ? ` and while resting below ${rest}%` : ""}.`);
      }
      say(n("spells.bless_mana_above") !== undefined, () =>
        `Blesses while mana stays above ${n("spells.bless_mana_above")}%${b("spells.bless_in_combat") ? ", in fights too" : ", between fights only"}.`,
      );
      const check = n("spells.bless_check_seconds");
      if (check === 0) out.push("Never looks to see a blessing is still on.");
      else say(check !== undefined, () => `Looks every ${plural(check!, "second")} that its blessings are on.`);
      if (b("spells.keep_regen_buff")) out.push("Keeps the regen spell up on Quicksilver 1.20.");
      break;
    }
    case "boss_fights": {
      const [hang, casts, area] = [n("health.boss_hangup_below_hp"), n("spells.boss_max_casts_per_monster"), n("spells.boss_area_max_casts")];
      say(hang !== undefined, () =>
        b("health.hangup") === false ? "In boss fight mode it never flees and never hangs up." : `In boss fight mode it never flees, and hangs up below ${hang}%.`,
      );
      say(casts !== undefined && area !== undefined, () =>
        `Attack casts at one monster: ${limit(casts!, plural(casts!, "cast"))}; area casts a fight: ${limit(area!, plural(area!, "cast"))}, whatever the mana.`,
      );
      break;
    }
    case "party": {
      say(w("party.rank") !== undefined, () => `Stands in the ${w("party.rank")} rank.`);
      const [fight, rest] = [n("party.heal_member_in_combat_below_hp"), n("party.heal_member_resting_below_hp")];
      if (fight === 0 && rest === 0) out.push("Heals no party member.");
      else
        say(fight !== undefined && rest !== undefined, () => {
          const parts = [fight ? `below ${fight}% in a fight` : "", rest ? `below ${rest}% at rest` : ""].filter(Boolean);
          return `Heals party members ${parts.join(" and ")}${w("party.heals") === "off" ? ", one at a time" : ""}.`;
        });
      const [sep, resting] = [n("party.wait_separated_minutes"), n("party.wait_rest_minutes")];
      say(sep !== undefined && resting !== undefined, () =>
        `A leader waits ${plural(sep!, "minute")} for a separated member and ${plural(resting!, "minute")} for a resting party.`,
      );
      if (b("party.help_bash")) out.push("Helps the leader bash doors.");
      break;
    }
    case "coins": {
      const coins = (
        [
          ["cash.silver", "silver"],
          ["cash.gold", "gold"],
          ["cash.platinum", "platinum"],
          ["cash.runic", "runic coins"],
        ] as const
      )
        .filter(([k]) => b(k))
        .map(([, name]) => name);
      const load = w("cash.max_encumbrance");
      if (coins.length === 0) out.push("Picks up no coins.");
      else
        out.push(
          `Picks up ${coins.length > 1 ? coins.slice(0, -1).join(", ") + " and " + coins.at(-1) : coins[0]}${load ? `, up to a ${load} load` : ""}.`,
        );
      if (b("cash.stash_on_loop")) out.push("Stashes silver, gold and copper at the loop's start.");
      if (extra.collect) out.push(`Collects ${plural(extra.collect, "item")} off the floor.`);
      break;
    }
    case "travel": {
      if (b("bot.start_on_logon") !== undefined)
        out.push(b("bot.start_on_logon") ? "Starts the bot on entering the realm." : "Waits for you to start the bot.");
      say(w("bot.log_off") !== undefined, () => (w("bot.log_off") === "clean" ? "Leaves the realm by a clean exit." : "Leaves the realm by hanging up."));
      say(n("movement.search_limit") !== undefined, () => `Searches up to ${plural(n("movement.search_limit")!, "time")} for a hidden exit.`);
      say(n("bot.leg_tries") !== undefined && n("bot.passed_by_minutes") !== undefined, () =>
        `Passes a stop by after ${plural(n("bot.leg_tries")!, "try", "tries")}, for ${plural(n("bot.passed_by_minutes")!, "minute")}.`,
      );
      break;
    }
    case "monster_rules":
      if (extra.rules !== undefined) out.push(`${plural(extra.rules, "rule")}: the defaults and yours.`);
      break;
  }
  return out;
}

/** One thing in a section's grid: a setting, or a list kept with the bot. */
export type SectionItem = { kind: "row"; row: SettingRow } | { kind: "extra"; id: Extra["id"] };

/** The setting a list kept with the bot follows, where it shows. */
const EXTRA_AFTER: Partial<Record<Extra["id"], string>> = {
  attack_spell: "spells.attack",
  area_spell: "spells.area",
};

/**
 * A section's grid: its rows that show, with the lists kept with the bot that belong there
 * (`extras`, the ones to show) each after the setting it goes with, or at the end.
 */
export function sectionItems(rows: SettingRow[], section: SectionId, shown: Shown, onlySet: boolean, extras: Extra["id"][]): SectionItem[] {
  const items: SectionItem[] = sectionRows(rows, section, shown, onlySet).map((row) => ({ kind: "row", row }));
  for (const e of EXTRAS.filter((x) => x.section === section && x.id !== "monster_rules" && extras.includes(x.id))) {
    const after = EXTRA_AFTER[e.id];
    const at = after ? items.findIndex((i) => i.kind === "row" && i.row.key === after) : -1;
    if (at >= 0) items.splice(at + 1, 0, { kind: "extra", id: e.id });
    else items.push({ kind: "extra", id: e.id });
  }
  return items;
}

/** Where a ruler's tag goes: above or below the bar, on the lane next to it (0) or the next
 * one out (1). */
export interface TagPlace {
  side: "above" | "below";
  lane: number;
}

/**
 * Places a ruler's tags so none covers another: each on its own side if the lane by the bar
 * is free there, else the other side, else a lane further out. `width` is the bar's in pixels;
 * a tag's width is guessed from its text.
 */
export function placeTags(tags: { key: string; value: number; text: string; side: "above" | "below" }[], width: number): Record<string, TagPlace> {
  const used: Record<string, [number, number][]> = {};
  const out: Record<string, TagPlace> = {};
  const sorted = [...tags].sort((a, b) => a.value - b.value);
  for (const t of sorted) {
    const w = t.text.length * 7 + 10;
    const x = (t.value / 100) * width;
    const span: [number, number] = [x - w / 2, x + w / 2];
    const other = t.side === "above" ? "below" : "above";
    const slots: TagPlace[] = [
      { side: t.side, lane: 0 },
      { side: other, lane: 0 },
      { side: t.side, lane: 1 },
      { side: other, lane: 1 },
    ];
    const free = (s: TagPlace) => !(used[`${s.side}${s.lane}`] ?? []).some(([a, b]) => span[0] < b && a < span[1]);
    const place = slots.find(free) ?? { side: t.side, lane: 0 };
    (used[`${place.side}${place.lane}`] ??= []).push(span);
    out[t.key] = place;
  }
  return out;
}

/**
 * The blessings a character keeps up, for the settings view's Healing and blessings section
 * (they are kept with the bot and changed in the Blessings panel): one line per ticked spell,
 * with the other characters it is kept on. Empty when none is ticked.
 */
export function blessingLines(b: Blessings | undefined): string[] {
  if (!b) return [];
  return b.spells
    .filter((s) => s.chosen || s.others.some((o) => o.chosen))
    .map((s) => {
      const on = [...(s.chosen ? ["itself"] : []), ...s.others.filter((o) => o.chosen).map((o) => o.name)];
      return `${s.name}: on ${on.join(", ")}`;
    });
}

/**
 * The character's party, for the settings view's Party section (kept with the bot and changed
 * in the Parties panel): who leads, who follows, who guards whom and who attacks last.
 * Undefined when it is in no party.
 */
export function partyLines(parties: PartyStatus[] | undefined, id: string, name: (id: string) => string): string[] | undefined {
  const p = parties?.find((x) => x.party.leader === id || x.party.followers.includes(id))?.party;
  if (!p) return undefined;
  const out = [`${name(p.leader)} leads; ${p.followers.map(name).join(", ") || "no one"} ${p.followers.length === 1 ? "follows" : "follow"}`];
  for (const g of p.guards ?? []) out.push(`${name(g.guard)} guards ${name(g.ward)}`);
  if (p.attack_last) out.push(`${name(p.attack_last)} attacks last`);
  return out;
}
