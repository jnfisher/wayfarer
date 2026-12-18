// The words on the new map's cards (C-171): a room's (`map_room`) and a marked exit's
// (`map_exit`), as the brain sends them (C-163). No Svelte, so the tests read them directly.

import type { MapBoss, MapCardExit, MapExitCard, MapRoomCard, Position } from "../proto";
import { agoText, minutesText } from "./map";
import { DIR_WORDS, DIRS, MARK_GATE, MARK_HIDDEN, MARK_LOCKED, MARK_NONE, MARK_PHRASE } from "./sheet";

/** An exit card's key in the page's store. */
export function exitCardKey(session: string, map: number, room: number, dir: string): string {
  return `${map} ${room} ${dir} ${session}`;
}

/** The believed room as the old map's corner said it: `1:2140`, `1:2140 (1 of 3)` while the
 * brain is unsure, `unknown` without a position. */
export function positionText(p: Position | undefined): string {
  if (p?.map == null || p.room == null) return "unknown";
  return `${p.map}:${p.room}${p.candidates > 1 ? ` (1 of ${p.candidates})` : ""}`;
}

/** The tip over a room on the new map: its `map:room`, and a boss lair's bosses before it
 * (`☠ fire giant · 1:2140`; `a boss lair` until its card names them). */
export function roomTip(map: number, room: number, lair: boolean, bosses: string[] = []): string {
  const key = `${map}:${room}`;
  return lair ? `☠ ${bosses.length > 0 ? bosses.join(", ") : "a boss lair"} · ${key}` : key;
}

/** `Up`, `A locked door`: the first letter raised. */
export function capital(s: string): string {
  return s ? s[0].toUpperCase() + s.slice(1) : s;
}

/** A way's name in words: `north`, `up`, or a room command as it is typed (`go vortex`). */
export function wayWord(dir: string): string {
  const i = (DIRS as readonly string[]).indexOf(dir);
  return i >= 0 ? DIR_WORDS[i] : dir;
}

/** The kind of room in a word, and its shop's name: `Shop · Ironworks`. */
export function kindLine(card: MapRoomCard): string | undefined {
  const kind = card.kind ? capital(card.kind) : undefined;
  if (card.shop) return kind && card.shop.name !== card.name ? `${kind} · ${card.shop.name}` : capital(card.shop.kind);
  if (card.lair || card.bosses?.length) return "Boss lair";
  return kind;
}

/** How far it is: `Here`, `3 rooms from Kasimir`, `No route: the door …`. */
export function distanceLine(card: MapRoomCard, who: string, here: boolean): string {
  if (here) return `${who} is here`;
  if (card.steps !== undefined) return `${card.steps} ${card.steps === 1 ? "room" : "rooms"} from ${who}`;
  if (card.no_route) return `No route${card.why ? `: ${card.why}` : ""}`;
  return "Far, or where the character is is not known";
}

/** A boss's line: when it last fell to this character and when it should be up. */
export function bossLine(b: MapBoss, who: string, now = Date.now()): string {
  const fell = b.last_killed ? `last fell to ${who} ${agoText(b.last_killed, now)}` : `never killed by ${who}`;
  const up =
    b.up_in_minutes !== undefined
      ? `up in ${minutesText(b.up_in_minutes)}`
      : b.regen_hours !== undefined || !b.last_killed
        ? "should be up"
        : "back time not known";
  return `${fell} · ${up}`;
}

/** What a trainer trains: `levels 2 to 10, Warriors`. */
export function trainerLine(card: MapRoomCard): string | undefined {
  const s = card.shop;
  if (!s || s.kind !== "trainer") return undefined;
  const parts = [s.levels ? `levels ${s.levels}` : "", s.class ? `${s.class}s` : ""].filter(Boolean);
  return parts.length > 0 ? parts.join(", ") : undefined;
}

/** The exits as chips, in the brain's order: the way, marked or barred. */
export function exitChips(card: MapRoomCard): { dir: string; word: string; title: string; marked: boolean; barred: boolean }[] {
  return card.exits.map((e: MapCardExit) => ({
    dir: e.dir,
    word: wayWord(e.dir),
    title: `${capital(e.what)}${e.barred ? ": this character cannot pass" : ""}`,
    marked: e.mark !== MARK_NONE,
    barred: !!e.barred,
  }));
}

/** An exit card's title: `Locked door, south`. */
export function exitTitle(card: MapExitCard): string {
  const kind = card.kind.replace(/^(an?|the) /i, "");
  return `${capital(kind)}, ${wayWord(card.dir)}`;
}

/** Whether the character has what the exit needs, in words: `Kasimir has it: on the key ring`. */
export function exitHas(card: MapExitCard, who: string): { text: string; tone: "good" | "bad" | "dim" } | undefined {
  if (!card.needs) return undefined;
  if (card.meets === true) return { text: `${who} has it${card.has ? `: ${card.has}` : ""}`, tone: "good" };
  if (card.meets === false) return { text: `${who} does not have it${card.has ? ` (${card.has})` : ""}`, tone: "bad" };
  return { text: `Not known yet whether ${who} has it`, tone: "dim" };
}

/** A mark's kind for a tip, from its code alone. */
export function markWords(mark: number): string {
  switch (mark) {
    case MARK_LOCKED:
      return "locked";
    case MARK_HIDDEN:
      return "hidden";
    case MARK_PHRASE:
      return "a phrase or command";
    case MARK_GATE:
      return "asks something";
    case MARK_NONE:
      return "an exit";
    default:
      return "a door";
  }
}
