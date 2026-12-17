// The bot's controls on a tile (docs/web-ui.md, "The bot"): the buttons in the header, the
// narration line under it, and what F9 and F10 do. The glyphs are the VGA font's own (code page
// 437 has ► and ■ but no pause sign, so pause is ║).

import type { Bot, BotAction, Place, SessionAction } from "../proto";
import { followerErrands } from "./parties";

export interface BotButton {
  action: BotAction;
  label: string;
  title: string;
}

/** Cells one button takes in the header: `[►]`. */
export const BUTTON_CELLS = 3;

const START: BotButton = { action: "start", label: "►", title: "Start the bot here: fight what comes, rest when low (F9)" };
const PAUSE: BotButton = { action: "pause", label: "║", title: "Pause the loop or Go to; ► goes on with it (F9)" };
const OFF: BotButton = { action: "pause", label: "║", title: "Turn the bot off: you play (F9)" };
const RESUME: BotButton = { action: "resume", label: "►", title: "Go on with the loop or Go to (F9)" };
const STOP: BotButton = { action: "stop", label: "■", title: "Drop the loop or Go to: the bot plays where it is (F10)" };
const DROP: BotButton = { action: "stop", label: "■", title: "Drop the loop or Go to: the bot stays off (F10)" };

/** The bot is on a loop or a Go to (a journey): ║ keeps it, ■ drops it. */
export function hasRoute(bot: Bot | undefined): boolean {
  return !!(bot?.task || bot?.journey);
}

/**
 * The buttons for the bot's state (docs/web-ui.md "The bot"): ► when off; ║ when on, and ■ beside
 * either while it has a loop or a Go to to drop. None without a bot.
 */
export function botButtons(bot: Bot | undefined): BotButton[] {
  const route = hasRoute(bot);
  switch (bot?.state) {
    case "stopped":
      return [START];
    case "running":
      return route ? [PAUSE, STOP] : [OFF];
    case "paused":
      return route ? [RESUME, DROP] : [RESUME];
    default:
      return [];
  }
}

/** Cells the buttons take, with the ` ═ ` after them; 0 without a bot. */
export function botWidth(bot: Bot | undefined): number {
  const n = botButtons(bot).length;
  return n === 0 ? 0 : n * BUTTON_CELLS + 3;
}

/** The line under the header while the bot is running or paused; null otherwise. */
export function narrationLine(bot: Bot | undefined): string | null {
  if (!bot || bot.state === "stopped") return null;
  return bot.narration || (bot.state === "paused" ? "Paused" : "Running");
}

export const PAUSE_KEY = "F9";
export const START_KEY = "F10";

/**
 * What a key asks of a bot in this state: `F9` is ║ and ► (pause, resume, or start when off);
 * `F10` is ■ (it drops the loop or Go to; with none, it turns a bot that is on off, and starts
 * one that is off).
 */
export function botKeyAction(key: string, bot: Bot | undefined): BotAction | null {
  if (!bot) return null;
  if (key === PAUSE_KEY) {
    return bot.state === "running" ? "pause" : bot.state === "paused" ? "resume" : "start";
  }
  if (key === START_KEY) return bot.state === "stopped" ? "start" : "stop";
  return null;
}

export interface LinkButton {
  action: SessionAction;
  label: string;
  title: string;
}

/**
 * The tile's connection button: connect when the session is closed or lost, log off while it is
 * connected in any way. None while it is connecting.
 */
export function linkButton(state: string): LinkButton | null {
  switch (state) {
    case "closed":
    case "lost":
      return { action: "connect", label: "connect", title: "Connect and log on" };
    case "connected":
    case "logon":
    case "menu":
    case "realm":
      return { action: "log_off", label: "log off", title: "Log off cleanly and disconnect (it stays off until you connect)" };
    default:
      return null;
  }
}

/** Cells the connection button takes, with the space before it (and connect's `▾`); 0 when
 * there is none. */
export function linkWidth(state: string): number {
  const b = linkButton(state);
  return b ? b.label.length + 3 + (b.action === "connect" ? 1 : 0) : 0;
}

/** What the connect menu's recovery does (C-093). */
export const RECOVER_TITLE =
  "Connect with the bot left stopped (so it does not hang up again at low HP) and sysop goto Silvermere at the first prompt, before anything attacks";

/** The towns `sysop goto` takes (C-080, `kb/navigation.md` "SYSOP GOTO"), as the brain names them. */
export const TOWNS: { town: string; label: string }[] = [
  { town: "newhaven", label: "Newhaven" },
  { town: "silvermere", label: "Silvermere" },
  { town: "rhudaur", label: "Rhudaur" },
  { town: "khazarad", label: "Khazarad" },
  { town: "lostcity", label: "Lost City" },
];

/** What a sysop goto from `who`'s menu does: its whole party goes when it is in one. */
export function sysGotoTitle(party: boolean): string {
  return party
    ? "Teleport the whole party with sysop goto; it forms up again there (a running bot keeps running)"
    : "Teleport with sysop goto (a running bot keeps running)";
}

export interface ErrandItem {
  /** A `bot_control` action, or `spell_plan`: a read-only plan, asked for with its own message. */
  action: BotAction | "spell_plan";
  label: string;
  title: string;
  disabled: boolean;
}

/** Cells the boss fight toggle `[-]` (`[☠]` when on, C-100; only with a bot) and the errand
 * menu button `[▼]` (with a brain) take, each with the space before it. */
export function menuWidth(state: string, hasBrain: boolean, hasBot = hasBrain): number {
  if (state !== "realm") return 0;
  return (hasBrain ? 4 : 0) + (hasBot ? 4 : 0);
}

/** The boss fight toggle's title: what it does now (C-100). */
export function bossTitle(on: boolean, party = false): string {
  const who = party ? " For the whole party (Alt+K); Shift+click for this character only." : "";
  return (
    (on
      ? "Boss fight mode is on: fighting where it stands, no fleeing, no walking, no blessings; hangs up at its own line. Click to turn it off."
      : "Boss fight mode: fight where it stands, never flee or walk, no blessings, its own casts limit and hang-up line. Turning it on stops a loop or Go to and starts a stopped bot.") +
    who
  );
}

/**
 * The flee switch's title (C-143): on, off, or off for boss fight mode, which never flees.
 */
export function fleeTitle(on: boolean, boss: boolean): string {
  if (boss) return "Fleeing: never in boss fight mode. Turn boss fight mode off to choose.";
  return on
    ? "Fleeing is on: below the flee line it runs from what attacks it. Click to turn it off: it stays, fights what attacks it and rests where it is."
    : "Fleeing is off: below the flee line it stays, fights what attacks it and rests where it is. Click to turn it on. Start, a loop and a Go to turn it on; entering the realm (a reconnect too) turns it off.";
}

/**
 * The Combat switch's title (C-161): on, off, or held off by a Go to that fights nothing on the
 * way (`held`).
 */
export function combatTitle(on: boolean, held: boolean): string {
  if (held)
    return "Combat is off for this Go to: it fights nothing on the way. Click to fight on the way; once it arrives, the character's own switch is back.";
  return on
    ? "Combat is on: the bot fights as its settings say. Click to turn it off: it attacks nothing and does not fight back, and a fight under way is broken off."
    : "Combat is off: it attacks nothing and does not fight back; it still heals, rests, walks and flees. Click to turn it on. Start, a loop and a Go to leave it as it is.";
}

/**
 * The entries of a tile's errand menu: pick up all, equip all, train and recover the death pile
 * (not while an errand is on), and cancel while one is. With the bot running they go too (C-079):
 * its loop or Go to stops, and it keeps running beside the errand, fighting what comes.
 */
export function errandItems(
  bot: Bot | undefined,
  errand: string | undefined,
  places: Place[] = [],
): ErrandItem[] {
  const busy = errand !== undefined;
  const running = bot?.state === "running";
  const why = busy ? "An errand is in progress" : "";
  /** What a running bot does when the errand starts. */
  const beside = running ? " (the bot's loop or Go to stops; it keeps running and fights)" : "";
  const items: ErrandItem[] = [
    {
      action: "pick_up_all",
      label: "Pick up all",
      title: why || `Take the coins and the items on the floor here${beside}`,
      disabled: busy,
    },
    {
      action: "equip_all",
      label: "Equip all",
      title: why || `Wear and wield what is carried, into empty slots only${beside}`,
      disabled: busy,
    },
  ];
  const died = places.some((p) => p.kind === "death");
  items.push(
    {
      action: "train",
      label: "Train",
      title: why || `Walk to the right trainer and train levels; stays there for you to train stats${beside}`,
      disabled: busy,
    },
    {
      action: "recover_pile",
      label: "Recover death pile",
      title:
        why ||
        (died ? `Walk to where the character last died, pick up what is there and equip it${beside}` : "No death on record"),
      disabled: busy || !died,
    },
  );
  items.push({
    action: "spell_plan",
    label: "Spell plan…",
    title: "Which spells the class lacks, where to buy them and what they cost",
    disabled: false,
  });
  if (busy) items.push({ action: "cancel_errand", label: "Cancel errand", title: errand, disabled: false });
  return items;
}

// ---------------------------------------------------------------------------------------------
// The pane's controls (C-168, docs/web-ui.md "The pane's controls"): the new page's second row
// asks "what is the bot doing?" with one control of four states, exactly one lit, and "how does
// it behave?" with two switches. Everything else of today's tile is in the `⋯` menu. This is the
// row as data; `play/PaneHeader.svelte` draws it and sends what each click says.

/** The four states of the one control. */
export type PaneState = "off" | "stay" | "route" | "boss";

/**
 * One message a click sends, as the gateway client's methods take it; `open_route` is the page's
 * own: it opens the map on its loops and Go to box. Nothing here is a message the protocol lacks.
 */
export type PaneSend =
  | { msg: "bot_control"; session: string; action: BotAction }
  | { msg: "set_boss_mode"; session: string; on: boolean }
  | { msg: "set_flee"; session: string; on: boolean }
  | { msg: "set_combat"; session: string; on: boolean }
  | { msg: "session_control"; session: string; action: SessionAction }
  | { msg: "recover_to"; session: string; town: string }
  | { msg: "sys_goto"; session: string; town: string }
  | { msg: "open_route" };

/** The pane's character and its party, for the clicks that go to the whole party. */
export interface PaneParty {
  session: string;
  /** Every session of its party, itself included (`partySessions`); itself alone when in none. */
  sessions: string[];
  /** It follows a leader: Stay reads Follow. */
  follower: boolean;
}

export interface PaneSegment {
  state: PaneState;
  label: string;
  /** The bot is in this state. Exactly one segment is lit. */
  lit: boolean;
  /**
   * Shown but not lit: a route or boss fight mode the bot keeps while it is off ("· paused"). A
   * click goes on with it.
   */
  kept: boolean;
  title: string;
  /** What a click sends; empty for the lit one. */
  sends: PaneSend[];
  /** What a Shift+click sends: boss fight mode for this character alone. */
  shiftSends: PaneSend[];
  /** The route's `✕`, while there is a route to drop. */
  drop?: { title: string; sends: PaneSend[] };
}

export interface PaneSwitch {
  on: boolean;
  /** Locked (Flee when low in boss fight mode): struck through, a click does nothing. */
  locked: boolean;
  title: string;
  sends: PaneSend[];
}

/** The tone of the narration's dot: the mode's colour. */
export type PaneTone = "off" | "paused" | "stay" | "route" | "boss" | "errand";

export interface PaneMenuItem {
  /** What the item is, for the page: `server` is a heading, the rest are clickable. */
  kind: "server" | "errand" | "spell_plan" | "sysop" | "log_off" | "settings" | "alone" | "minimise" | "help";
  label: string;
  title: string;
  disabled: boolean;
  sends: PaneSend[];
  /** The towns of Sysop goto: a submenu. */
  towns?: { label: string; sends: PaneSend[] }[];
  /** The key that does the same, shown beside it. */
  key?: string;
}

export type PaneControls =
  | {
      kind: "bot";
      lit: PaneState;
      segments: PaneSegment[];
      combat: PaneSwitch;
      flee: PaneSwitch;
      narration: { text: string; title: string; tone: PaneTone };
      /** An errand under way, with its Cancel errand on the narration line. */
      errand: { text: string; cancel: PaneSend[] } | null;
      menu: PaneMenuItem[];
    }
  | {
      /** Not in the realm: the connection's badge and Connect (or Log off) take the row. */
      kind: "connection";
      badge: string;
      link: (LinkButton & { sends: PaneSend[] }) | null;
      /** Connect's `▾`: "Connect and recover in Silvermere". */
      recover: { label: string; title: string; sends: PaneSend[] } | null;
      menu: PaneMenuItem[];
    }
  | {
      /** In the realm with no brain attached or no bot record yet. */
      kind: "none";
      text: string;
      menu: PaneMenuItem[];
    };

/** Where the session is, for the row and the menu. */
export interface PaneLink {
  /** The session's state (`SessionInfo.state`). */
  state: string;
  /** The game server's address, shown at the top of `⋯`. */
  server: string;
  /** A brain is attached and knows the character. */
  brain: boolean;
}

/** What else the menu needs: the errand under way and the places (a death on record). */
export interface PaneMore {
  errand?: string;
  places?: Place[];
  /** The name of the leader a follower follows, for the errand titles. */
  following?: string | null;
  /** The pane is shown alone (Alt+Z). */
  alone?: boolean;
}

/** The route's label: "⟳ Orc Barracks 53/104" for a loop, "→ Newhaven, Arena" for a Go to. */
export function routeLabel(bot: Bot | undefined, paused = false): string | null {
  if (bot?.task) {
    const t = bot.task;
    if (paused) return `⟳ ${t.loop_name} · paused`;
    return t.stops.length > 0 ? `⟳ ${t.loop_name} ${t.stop + 1}/${t.stops.length}` : `⟳ ${t.loop_name}`;
  }
  if (bot?.journey) return paused ? `→ ${bot.journey.name} · paused` : `→ ${bot.journey.name}`;
  return null;
}

/** Which state is lit. Boss fight mode with the bot off lights Off and keeps Boss shown. */
export function paneState(bot: Bot): PaneState {
  if (bot.state !== "running") return "off";
  if (bot.boss_mode) return "boss";
  return hasRoute(bot) ? "route" : "stay";
}

const ctl = (session: string, action: BotAction): PaneSend => ({ msg: "bot_control", session, action });
const bossTo = (sessions: string[], on: boolean): PaneSend[] =>
  sessions.map((session) => ({ msg: "set_boss_mode", session, on }));

/**
 * The pane's second row for this bot (C-168): which state is lit, the route's label, what each
 * click sends, the two switches and why one is locked, the narration line and the `⋯` menu.
 * `sysop` puts Sysop goto in the menu.
 */
export function paneControls(
  bot: Bot | undefined,
  party: PaneParty,
  link: PaneLink,
  sysop: boolean,
  more: PaneMore = {},
): PaneControls {
  const id = party.session;
  const menu = paneMenu(bot, party, link, sysop, more);
  if (link.state !== "realm") {
    const l = linkButton(link.state);
    return {
      kind: "connection",
      badge: link.state,
      link: l && { ...l, sends: [{ msg: "session_control", session: id, action: l.action }] },
      recover:
        l?.action === "connect"
          ? {
              label: "Connect and recover in Silvermere",
              title: RECOVER_TITLE,
              sends: [{ msg: "recover_to", session: id, town: "silvermere" }],
            }
          : null,
      menu,
    };
  }
  if (!link.brain || !bot) return { kind: "none", text: link.brain ? "no bot" : "no brain", menu };

  const lit = paneState(bot);
  const route = hasRoute(bot);
  const boss = bot.boss_mode ?? false;
  const paused = bot.state === "paused";
  const inParty = party.sessions.length > 1;
  // Leaving boss fight mode by another state: the whole party, or this one with Shift.
  const unboss = (alone: boolean): PaneSend[] => (boss ? bossTo(alone ? [id] : party.sessions, false) : []);
  /** What a click on a state sends, and with Shift. */
  const both = (f: (alone: boolean) => PaneSend[]) => ({ sends: f(false), shiftSends: f(true) });

  // Off: pause (F9). Off already: nothing.
  const off: PaneSegment = {
    state: "off",
    label: "Off",
    lit: lit === "off",
    kept: false,
    title:
      lit === "off"
        ? bot.state === "stopped"
          ? "The bot is off: it sends nothing, you play. Stay or a route turns it on (F9)"
          : `The bot is off: it sends nothing, you play.${route ? " Its route is kept: click it to go on." : ""}${boss ? " Boss fight mode is kept: click Boss to go on." : ""}`
        : `Turn the bot off: it sends nothing, you play (F9).${route ? " The route is kept, shown paused." : ""}${boss ? " Boss fight mode ends." : ""}`,
    ...both((alone) => (lit === "off" ? [] : [...unboss(alone), ctl(id, "pause")])),
  };

  // Stay (Follow): on with no route.
  const word = party.follower ? "Follow" : "Stay";
  const stayDoes = party.follower
    ? "on, following the party: it heals, blesses, rests and fights where the party is"
    : "on with no route: it heals, blesses, rests and fights where it stands";
  const stay: PaneSegment = {
    state: "stay",
    label: word,
    lit: lit === "stay",
    kept: false,
    title:
      lit === "stay"
        ? `The bot is ${stayDoes}`
        : lit === "route"
          ? `Drop the route and stay ${stayDoes.replace(/^on /, "")} (F10)`
          : lit === "boss"
            ? `End boss fight mode and stay ${stayDoes.replace(/^on /, "")}.${inParty ? " For the whole party; Shift+click for this character only." : ""}`
            : `Turn the bot ${stayDoes} (F9)${route ? ". The kept route is dropped" : ""}`,
    ...both((alone) => {
      switch (lit) {
        case "stay":
          return [];
        case "route":
          return [ctl(id, "stop")];
        case "boss":
          return unboss(alone);
        case "off":
          // Stopped: start here. Paused with a route: drop it (the bot stops), then start
          // here. Paused with none: go on.
          if (bot.state === "stopped") return [...unboss(alone), ctl(id, "start")];
          if (route) return [...unboss(alone), ctl(id, "stop"), ctl(id, "start")];
          return [...unboss(alone), ctl(id, "resume")];
      }
    }),
  };

  // The route: a loop or a Go to, or "Route…" to choose one on the map.
  const label = routeLabel(bot, paused);
  const routeSeg: PaneSegment = {
    state: "route",
    label: label ?? "Route…",
    lit: lit === "route",
    kept: paused && route,
    title: !route
      ? "Choose a loop or a Go to: opens the map on its loops and Go to box (Alt+G)" +
        (boss ? ". Boss fight mode ends" : "")
      : lit === "route"
        ? bot.journey
          ? `Going to ${bot.journey.name}. ✕ drops it and the bot stays on (F10)`
          : `Looping ${bot.task?.loop_name}. ✕ drops it and the bot stays on (F10)`
        : "Go on with the route (F9)",
    ...both((alone) => {
      if (!route) return [...unboss(alone), { msg: "open_route" }];
      if (lit === "route") return [];
      return [ctl(id, "resume")];
    }),
    drop: route
      ? {
          title: paused
            ? "Drop the loop or Go to: the bot stays off (F10)"
            : "Drop the loop or Go to: the bot stays on where it is (F10)",
          sends: [ctl(id, "stop")],
        }
      : undefined,
  };

  // Boss: whole party, Shift for one (Alt+K). With the bot off and boss fight mode kept, a click
  // goes on with it.
  const bossKept = boss && lit === "off";
  const bossSeg: PaneSegment = {
    state: "boss",
    label: "Boss",
    lit: lit === "boss",
    kept: bossKept,
    title: bossKept
      ? "Boss fight mode is kept while the bot is off: click to go on with it (F9)"
      : bossTitle(boss, inParty),
    ...both((alone) => {
      if (lit === "boss") return [];
      // Paused in boss fight mode the brain is Stopped (a pause with no route stops), and
      // resume only acts on Paused: start then, as F9 does.
      if (bossKept) return [ctl(id, bot.state === "stopped" ? "start" : "resume")];
      return bossTo(alone ? [id] : party.sessions, true);
    }),
  };

  const combatOn = !(bot.combat_off ?? false);
  const held = !combatOn && (bot.journey?.passive ?? false);
  const fleeOn = (bot.flee_on ?? false) && !boss;
  const errand = more.errand;
  const tone: PaneTone =
    errand !== undefined
      ? "errand"
      : lit === "off"
        ? bot.state === "stopped"
          ? "off"
          : "paused"
        : lit;
  const text = errand ?? narrationLine(bot) ?? "Bot off. It sends nothing: you play";
  return {
    kind: "bot",
    lit,
    segments: [off, stay, routeSeg, bossSeg],
    combat: {
      on: combatOn,
      locked: false,
      title: combatTitle(combatOn, held),
      sends: [{ msg: "set_combat", session: id, on: !combatOn }],
    },
    flee: {
      on: fleeOn,
      locked: boss,
      title: fleeTitle(fleeOn, boss),
      sends: boss ? [] : [{ msg: "set_flee", session: id, on: !fleeOn }],
    },
    narration: { text, title: errand !== undefined ? "An errand: Cancel errand ends it" : (bot.reason ?? ""), tone },
    errand: errand !== undefined ? { text: errand, cancel: [ctl(id, "cancel_errand")] } : null,
    menu,
  };
}

/**
 * The pane's `⋯` menu (C-168): the server's address at the top; today's errands, each greyed
 * when it cannot run, and Cancel errand; Sysop goto with its towns for a sysop character; Log off;
 * Show alone; Minimise (off the screen; the roster puts it back); Help.
 */
export function paneMenu(
  bot: Bot | undefined,
  party: PaneParty,
  link: PaneLink,
  sysop: boolean,
  more: PaneMore = {},
): PaneMenuItem[] {
  const id = party.session;
  const realm = link.state === "realm";
  const items: PaneMenuItem[] = [
    { kind: "server", label: `on ${link.server}`, title: "The game server", disabled: true, sends: [] },
  ];
  if (realm && link.brain) {
    const following = more.following ?? null;
    const errands = errandItems(bot, more.errand, more.places ?? []);
    // Cancel errand is always listed, greyed with none under way.
    if (more.errand === undefined)
      errands.push({ action: "cancel_errand", label: "Cancel errand", title: "No errand under way", disabled: true });
    for (const e of followerErrands(errands, following)) {
      items.push(
        e.action === "spell_plan"
          ? { kind: "spell_plan", label: e.label, title: e.title, disabled: e.disabled, sends: [] }
          : { kind: "errand", label: e.label, title: e.title, disabled: e.disabled, sends: [ctl(id, e.action)] },
      );
    }
    if (sysop) {
      const title = sysGotoTitle(party.sessions.length > 1);
      items.push({
        kind: "sysop",
        label: "Sysop goto",
        title,
        disabled: false,
        sends: [],
        towns: TOWNS.map((t) => ({ label: t.label, sends: [{ msg: "sys_goto", session: id, town: t.town }] })),
      });
    }
  }
  const l = linkButton(link.state);
  if (l?.action === "log_off")
    items.push({
      kind: "log_off",
      label: "Log off",
      title: l.title,
      disabled: false,
      sends: [{ msg: "session_control", session: id, action: "log_off" }],
    });
  items.push(
    {
      kind: "settings",
      label: "Settings…",
      title: "This character's settings, as a full view",
      disabled: false,
      sends: [],
      key: "Alt+T",
    },
    { kind: "alone", label: more.alone ? "Back to every pane" : "Show alone", title: "", disabled: false, sends: [], key: "Alt+Z" },
    {
      kind: "minimise",
      label: "Minimise",
      title: "Take the pane off the screen: it keeps playing, and the roster puts it back",
      disabled: false,
      sends: [],
    },
    { kind: "help", label: "Help", title: "", disabled: false, sends: [], key: "?" },
  );
  return items;
}

/** The gateway client's methods a pane's clicks use. */
export interface PaneClient {
  botControl(session: string, action: BotAction): boolean;
  setBossMode(session: string, on: boolean): boolean;
  setFlee(session: string, on: boolean): boolean;
  setCombat(session: string, on: boolean): boolean;
  sessionControl(session: string, action: SessionAction): boolean;
  recoverTo(session: string, town: string): boolean;
  sysGoto(session: string, town: string): boolean;
}

/** Send what a click on the pane's controls says, in order; `openRoute` opens the map's loops. */
export function sendPane(client: PaneClient, sends: PaneSend[], openRoute: () => void): void {
  for (const s of sends) {
    switch (s.msg) {
      case "bot_control":
        client.botControl(s.session, s.action);
        break;
      case "set_boss_mode":
        client.setBossMode(s.session, s.on);
        break;
      case "set_flee":
        client.setFlee(s.session, s.on);
        break;
      case "set_combat":
        client.setCombat(s.session, s.on);
        break;
      case "session_control":
        client.sessionControl(s.session, s.action);
        break;
      case "recover_to":
        client.recoverTo(s.session, s.town);
        break;
      case "sys_goto":
        client.sysGoto(s.session, s.town);
        break;
      case "open_route":
        openRoute();
        break;
    }
  }
}
