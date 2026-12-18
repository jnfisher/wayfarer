<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import Shell from "./shell/Shell.svelte";
  import TopBar from "./shell/TopBar.svelte";
  import Roster from "./shell/Roster.svelte";
  import Panel from "./shell/Panel.svelte";
  import { inertWhile, takeFocus } from "./lib/focus";
  import Play from "./play/Play.svelte";
  import Command from "./command/Command.svelte";
  import Damage from "./damage/Damage.svelte";
  import Combat from "./combat/Combat.svelte";
  import Settings from "./settings/Settings.svelte";
  import { fightsKey, type FightsMessage } from "./lib/damage";
  import { commandGroups, commandOrder, fleeLineOf, keepRoomCard, roomCardKey } from "./lib/command";
  import { Histories } from "./lib/input";
  import {
    loadPanes,
    panesShown,
    presetPanes,
    PRESETS,
    rosterOrder,
    savePanes,
    togglePane,
    type Preset,
  } from "./lib/panes";
  import { keepTerminals } from "./lib/terminals";
  import { loadViews, saveViews, type PaneView } from "./lib/reader";
  import { askedOldPage, OLD_PAGE_NOTICE, setTheme } from "./lib/theme";
  import {
    addSample,
    OVER_PANELS,
    overPanelOf,
    partyExpPerHour,
    pauseAll,
    pauseAllLabel,
    SAMPLE_MS,
    stillHeld,
    togglePanel,
    type ExpHistory,
    type OverPanel,
    type HeldBot,
    type MenuItem,
    type View,
  } from "./lib/shell";
  import { GatewayClient, gatewayUrl, type ConnectionStatus, type TokenStore } from "./lib/gateway";
  import Help from "./Help.svelte";
  import DevPanel from "./DevPanel.svelte";
  import MapPanel2 from "./map/MapPanel2.svelte";
  import MapDock from "./map/MapDock.svelte";
  import { indexSheet, type SheetIndex } from "./lib/sheet";
  import { exitCardKey } from "./lib/map-cards";
  import { loadMapPlace, saveMapPlace, type MapPlace } from "./lib/map-panel";
  import BlessingsPanel from "./BlessingsPanel.svelte";
  import PartiesPanel from "./PartiesPanel.svelte";
  import AccountsPanel from "./AccountsPanel.svelte";
  import GearPlanner from "./GearPlanner.svelte";
  import { detailKey, type CombatDetailMessage } from "./lib/combat-zoom";
  import { groupOf, loadKept, saveKept, scopeGroups, type Kept, type Scope } from "./lib/scope";
  import { gearRefusal, type GearDetailMessage, type GearPlanMessage } from "./lib/gear";
  import type { SectionId, SettingsMessage } from "./lib/settings";
  import { planRefusal, type SpellPlan } from "./lib/spells";
  import { STATS_REFRESH_MS, type Stats } from "./lib/stats";
  import { PAUSE_KEY, START_KEY, botKeyAction } from "./lib/bot";
  import {
    ACCOUNTS_PANEL_CODE,
    DEV_PANEL_CODE,
    FOCUS_TILE_CODE,
    GEAR_CODE,
    GO_CODE,
    HELP_KEY,
    KEYS_MODE_CODE,
    inOtherTextField,
    MAP_PANEL_CODE,
    PARTIES_PANEL_CODE,
    BLESSINGS_PANEL_CODE,
    SETTINGS_PANEL_CODE,
    STATS_PANEL_CODE,
    ZOOM_IN_KEYS,
    BOSS_MODE_CODE,
    PAUSE_ALL_KEY,
    ZOOM_TILE_CODE,
    ZOOM_OUT_KEYS,
    ZOOM_RESET_KEYS,
  } from "./lib/keys";
  import { LOOP_RADIUS, type Loops } from "./lib/map";
  import type { FoundMessage } from "./lib/goto";
  import { followingName, namesOf, partySessions } from "./lib/parties";
  import { TerminalSinks } from "./lib/sinks";
  import {
    addEvent,
    addNote,
    applyBrainState,
    applyCharacter,
    applyCharacterPatch,
    pruneCharacters,
    emptyBrainView,
    emptyDevLog,
    loadDevPrefs,
    saveDevPrefs,
  } from "./lib/state";
  import type { Accounts, Blessings, MapExitCard, MapRoomCard, PartyStatus, SessionInfo } from "./proto";

  let sessions = $state<SessionInfo[]>([]);
  const brain = $state(emptyBrainView());
  let status = $state<ConnectionStatus>("connecting");
  let reason = $state("");
  let retryInMs = $state(0);
  let focused = $state(0);
  let zooms = $state<Record<string, number>>({});
  /** The same for a pane shown alone (Alt+Z), kept apart: a smaller font there for more text is
   * not a smaller font with the others. */
  let fullZooms = $state<Record<string, number>>({});

  // The dev panel's buffers are plain (not `$state`); `devTick` says they changed, at most once
  // a frame, so a burst of events costs one redraw of the panel.
  const dev = emptyDevLog();
  let devTick = $state(0);
  let devFrame = 0;
  function devChanged() {
    if (devFrame) return;
    devFrame = requestAnimationFrame(() => {
      devFrame = 0;
      devTick += 1;
    });
  }
  const devPrefs = $state(loadDevPrefs(browserStorage()));
  $effect(() => saveDevPrefs(browserStorage(), { tab: devPrefs.tab }));

  // The brain's last `loops` per session.
  let loopsBySession = $state.raw<Record<string, Loops>>({});
  // The brain's last `spell_plan` per session, for the panes' errand menus.
  let plansBySession = $state.raw<Record<string, SpellPlan>>({});
  // Why the brain gave no spell plan, per session, until it gives one.
  let planRefusals = $state.raw<Record<string, string>>({});
  /** The panel over the view (C-175): Parties, Blessings, the gear planner, Accounts, Dev or
   * Help, one at a time. The gear planner's answers are kept per session. */
  let overPanel = $state<OverPanel | null>(null);
  function pressPanel(panel: OverPanel) {
    overPanel = togglePanel(overPanel, panel);
  }
  /** The top bar's menu is open: Esc closes it, and nothing under it with the same key. */
  let menuOpen = $state(false);
  let gearPlans = $state.raw<Record<string, GearPlanMessage>>({});
  let gearDetails = $state.raw<Record<string, GearDetailMessage>>({});
  let gearRefusals = $state.raw<Record<string, string>>({});
  // The brain's last `stats` per session.
  let statsBySession = $state.raw<Record<string, Stats>>({});
  /** The brain's `combat_detail` answers for the Combat view, by session and window. */
  let combatDetails = $state.raw<Record<string, CombatDetailMessage>>({});
  // The brain's last `settings` per session, for the settings view.
  let settingsBySession = $state.raw<Record<string, SettingsMessage>>({});
  // The brain's last `found` per session, for the map's go box.
  let foundBySession = $state.raw<Record<string, FoundMessage>>({});
  // The brain's last `parties` (undefined until the first since the brain attached).
  let parties = $state.raw<PartyStatus[] | undefined>(undefined);
  // The brain's last `blessings` (undefined until the first since the brain attached).
  let blessings = $state.raw<Blessings[] | undefined>(undefined);
  const names = $derived(namesOf(sessions));

  // A visit that asked for the old page (`?ui=old`, or the choice it kept) is told once that it
  // is gone (C-176).
  const askedOld = askedOldPage(location.search, browserStorage() as Storage | undefined);
  let oldPageNotice = $state(askedOld);
  if (askedOld) {
    // A reload does not say it again.
    const url = new URL(location.href);
    url.searchParams.delete("ui");
    history.replaceState(history.state, "", url);
  }

  /** A panel covers the view: the view is `inert` under it, so a click, Tab or a focus change in
   * the view (Alt+n, a chip) cannot take the keyboard. */
  const underPanel = $derived(overPanel !== null);
  // When the panel over the view closes and focus had nowhere to go back to (it was opened from
  // the menu, whose item is gone), the view's input line takes the keyboard again.
  let wasUnder = false;
  $effect(() => {
    const under = underPanel;
    if (wasUnder && !under)
      void tick().then(() => {
        const at = document.activeElement;
        if (at && at !== document.body && at.isConnected) return;
        document.querySelector<HTMLElement>(".body > .view input[aria-label='Input line']")?.focus();
      });
    wasUnder = under;
  });

  // Pause all (Shift+F9): the bots it paused and holds until pressed again, each with whether it
  // had a route (held paused, put back with resume) or not (held off, put back with start).
  let pauseHeld = $state<HeldBot[]>([]);
  const characters = $derived(brain.attached ? brain.characters : {});
  const pauseLabel = $derived(pauseAllLabel(characters, pauseHeld));
  // Enabled while it holds a bot to put back, paused or off, or some bot is running to pause.
  const pauseDisabled = $derived(
    stillHeld(characters, pauseHeld).length === 0 &&
      !sessions.some((s) => characters[s.id]?.bot?.state === "running"),
  );
  function pressPauseAll() {
    if (status !== "open" || !brain.attached) return;
    const { send, held } = pauseAll(sessions, brain.characters, pauseHeld);
    for (const [id, action] of send) client.botControl(id, action);
    pauseHeld = held;
  }

  // The party's exp per hour on the top bar, and its last hour, sampled every minute.
  const expRate = $derived(partyExpPerHour(sessions, characters));
  let expHistory = $state.raw<ExpHistory>([]);
  let sampledAt = $state(Date.now());
  $effect(() => {
    // Read without tracking: a character's patch must not restart the minute's timer.
    const sample = () =>
      untrack(() => {
        sampledAt = Date.now();
        expHistory = addSample(expHistory, sampledAt, expRate);
      });
    sample();
    const timer = setInterval(sample, SAMPLE_MS);
    return () => clearInterval(timer);
  });

  // The Play view (C-167): who is on screen (the roster's ticks, kept per browser), keys mode,
  // and each character's input history.
  const histories = new Histories();
  let paneChoice = $state.raw<string[] | null>(loadPanes(browserStorage() as Storage | undefined));
  const order = $derived(rosterOrder(sessions, brain.attached ? (parties ?? []) : []));
  const shownPanes = $derived(panesShown(paneChoice, order, sessions[focused]?.id));
  let keysId = $state<string | null>(null);
  // Each character's pane body, Terminal or Reader (C-169), kept per browser.
  let paneViews = $state.raw<Record<string, PaneView>>(loadViews(browserStorage() as Storage | undefined));
  function chooseView(id: string, view: PaneView) {
    paneViews = { ...paneViews, [id]: view };
    saveViews(browserStorage() as Storage | undefined, paneViews);
  }
  function choosePanes(ids: string[]) {
    paneChoice = ids;
    savePanes(browserStorage() as Storage | undefined, ids);
  }
  function togglePaneOf(id: string) {
    choosePanes(togglePane(shownPanes, id, order));
  }
  function pickPreset(preset: Preset) {
    choosePanes(presetPanes(preset, order, sessions[focused]?.id, characters, parties ?? []));
  }
  /** Focus a character in Play: one not on screen is put on it. */
  function focusPane(id: string | undefined) {
    const i = sessions.findIndex((s) => s.id === id);
    if (!id || i < 0) return;
    if (!shownPanes.includes(id)) choosePanes(togglePane(shownPanes, id, order));
    focused = i;
  }
  // On Play the focus is always a pane on screen; keys mode is the focused pane's only, on Play.
  $effect(() => {
    if (view !== "play") return;
    const id = sessions[focused]?.id;
    if (id && !shownPanes.includes(id) && shownPanes.length > 0) {
      const first = sessions.findIndex((s) => s.id === shownPanes[0]);
      if (first >= 0) focused = first;
    }
  });
  $effect(() => {
    if (
      keysId !== null &&
      (view !== "play" ||
        overPanel !== null ||
        keysId !== sessions[focused]?.id ||
        !shownPanes.includes(keysId))
    )
      keysId = null;
  });

  // The view (C-170): it opens on Command.
  let view = $state<View>("command");
  /** The settings view's section (C-174), kept while the view is closed. */
  let settingsSection = $state<SectionId>("staying_alive");
  /** The settings view on a character (the menu, Alt+T, a pane's Settings…), from the view it
   * was opened over; again goes back there. */
  let beforeSettings: View = "command";
  function openSettings(id?: string, section?: SectionId) {
    if (id) focusCard(id);
    if (section) settingsSection = section;
    overPanel = null;
    if (view === "settings" && !id && !section) {
      view = beforeSettings;
      return;
    }
    if (view !== "settings") beforeSettings = view;
    view = "settings";
  }
  /** The Command view's cards in order: what Alt+n counts there. */
  const commandIds = $derived(
    commandOrder(commandGroups(sessions, brain.attached ? (parties ?? []) : [], characters, names)),
  );
  /** Focus a character on the Command view: its card, without changing who Play shows. */
  function focusCard(id: string | undefined) {
    const i = sessions.findIndex((s) => s.id === id);
    if (id && i >= 0) focused = i;
  }
  /** A card's double click: Play on that character alone. */
  function playAlone(id: string) {
    const i = sessions.findIndex((s) => s.id === id);
    if (i < 0) return;
    choosePanes([id]);
    zoomedIn = false;
    focused = i;
    view = "play";
  }
  /** Whose fights Damage and Combat show, their windows and units: their own, shared between
   * the two, kept apart from Play's focus unless "Follow Play" is on, and kept between page
   * loads (lib/scope.ts). */
  const kept = $state<Kept>(loadKept(browserStorage() as Storage | undefined));
  $effect(() => {
    saveKept(browserStorage() as Storage | undefined, {
      scope: { ...kept.scope },
      follow: kept.follow,
      when: kept.when,
      units: kept.units,
      window: kept.window,
    });
  });
  /** A pill in Damage or Combat: that choice, no longer following Play. */
  function pickScope(scope: Scope) {
    kept.scope = scope;
    kept.follow = false;
  }
  /** "Play ↗", or a double click on a pill: Play, focused on that character. */
  function showInPlay(id: string) {
    focusPane(id);
    zoomedIn = false;
    view = "play";
  }
  /** The brain's `fights` answers for the Damage view (C-172), by `fightsKey`. */
  let fightsBy = $state.raw<Record<string, FightsMessage>>({});
  /** Each character's flee line, from its settings, for the cards' "under its flee line". */
  let fleeLines = $state.raw<Record<string, number>>({});
  /** The room cards, by character and room, for the room bar's few words (C-163). */
  let roomCards = $state.raw<Record<string, MapRoomCard>>({});
  const commandShown = $derived(view === "command" && status === "open" && brain.attached);
  // The flee lines are asked for once per character while Command shows, after the connection
  // opens or a brain attaches; a change saved later comes back with its `settings` answer.
  const fleeAsked = new Set<string>();
  $effect(() => {
    if (status !== "open" || !brain.attached) {
      fleeAsked.clear();
      return;
    }
    if (!commandShown) return;
    for (const s of sessions) {
      if (fleeAsked.has(s.id) || untrack(() => fleeLines[s.id]) !== undefined) continue;
      if (client.requestSettings(s.id, "character")) fleeAsked.add(s.id);
    }
  });
  // The focused character's room card, asked for when the page has none for the room it is
  // in and no request for it is out (a key, so a patch that leaves the room as it was asks
  // nothing). The cards are kept by character and room, so going back to a room has its words.
  const roomAt = $derived.by(() => {
    const id = sessions[focused]?.id;
    const at = id ? brain.characters[id]?.position : undefined;
    return id && at?.map !== undefined && at.room !== undefined ? roomCardKey(id, at.map, at.room) : "";
  });
  /** The rooms asked for and not yet answered. */
  const roomAsked = new Set<string>();
  $effect(() => {
    if (status !== "open" || !brain.attached) roomAsked.clear();
  });
  $effect(() => {
    const key = roomAt;
    if (!commandShown || !key || roomAsked.has(key) || untrack(() => roomCards[key])) return;
    const [map, room, ...rest] = key.split(" ");
    const id = rest.join(" ");
    if (client.requestMapRoom(id, Number(map), Number(room))) roomAsked.add(key);
  });
  // The attacks and the log's elements: the focused character's party's stats, asked for when
  // Command shows, when the focus or a run changes, and every minute.
  const commandParty = $derived(
    sessions[focused] ? partySessions(brain.attached ? (parties ?? []) : [], sessions[focused].id).join(",") : "",
  );
  const commandRuns = $derived(
    commandParty
      .split(",")
      .map((id) => (id ? (brain.characters[id]?.run?.run_started_at ?? "none") : ""))
      .join(","),
  );
  $effect(() => {
    const ids = commandParty ? commandParty.split(",") : [];
    void commandRuns;
    if (!commandShown || ids.length === 0) return;
    const ask = () => ids.forEach((id) => client.requestStats(id));
    ask();
    const timer = setInterval(ask, STATS_REFRESH_MS);
    return () => clearInterval(timer);
  });

  // The map panel (C-171): open or not, where it sits (kept in the browser), the
  // sheets it has been sent (kept while the brain's world pack is the same), why a character
  // has none, and the exit cards.
  let mapOpen = $state(false);
  let mapPlace = $state<MapPlace>(loadMapPlace(browserStorage()));
  let bodyW = $state(0);
  let bodyH = $state(0);
  let sheets = $state.raw<Record<number, SheetIndex>>({});
  let sheetMissing = $state.raw<Record<string, string>>({});
  let exitCards = $state.raw<Record<string, MapExitCard>>({});
  /** The sheets asked for and not yet answered: by id, or `own <session>`. */
  const sheetAsked = new Set<string>();
  /** Who asked for each sheet by id: a "missing" answer names no sheet, only the session. */
  const sheetAskedBy = new Map<string, string>();
  /** The world pack the sheets kept are from. */
  let sheetPack: string | undefined;
  const EXIT_CARDS_KEPT = 64;
  function askSheet(id: string, sheet?: number) {
    const key = sheet === undefined ? `own ${id}` : String(sheet);
    if (sheetAsked.has(key)) return;
    if (client.requestMapSheet(id, sheet)) {
      sheetAsked.add(key);
      if (sheet !== undefined) sheetAskedBy.set(key, id);
    }
  }
  function askRoomCard(id: string, map: number, room: number) {
    const key = roomCardKey(id, map, room);
    if (roomAsked.has(key)) return;
    if (client.requestMapRoom(id, map, room)) roomAsked.add(key);
  }
  function openMap(go = false) {
    overPanel = null;
    mapOpen = true;
    if (go) goAsked += 1;
  }
  /** Alt+M and the menu's Map: the map, or closed; under a panel it comes to the front. */
  function toggleMap() {
    if (overPanel) openMap();
    else mapOpen = !mapOpen;
  }
  /** The panel open now, for the menu's tick. */
  const activeMenu = $derived<MenuItem | null>(
    overPanel ??
      (view === "settings"
        ? settingsSection === "monster_rules"
          ? "monster-rules"
          : "settings"
        : mapOpen
          ? "map"
          : null),
  );

  /** A pick from the menu. */
  function openFromMenu(item: MenuItem) {
    const panel = overPanelOf(item);
    if (panel) {
      // The panels open over the view (C-175); again closes it.
      pressPanel(panel);
      return;
    }
    switch (item) {
      case "map":
        // Popped over or pinned (C-171).
        toggleMap();
        return;
      case "settings":
        // The settings are a full view (C-174).
        openSettings();
        return;
      case "monster-rules":
        // The settings view's own section (C-174).
        openSettings(undefined, "monster_rules");
        return;
    }
  }
  // Asked for whenever the connection opens or a brain attaches; changes come by themselves.
  $effect(() => {
    if (status !== "open" || !brain.attached) {
      parties = undefined;
      blessings = undefined;
      return;
    }
    client.requestParties();
    client.requestBlessings();
  });
  // The gateway's last `accounts`, and how the last save went, for the accounts panel.
  let accounts = $state.raw<Accounts | undefined>(undefined);
  let accountsResult = $state.raw<{ error?: string; at: number } | undefined>(undefined);
  // Asked for when the panel opens, and again as sessions change while it is open (each row
  // shows its session's reason).
  $effect(() => {
    if (status !== "open") {
      accounts = undefined;
      return;
    }
    if (overPanel !== "accounts") return;
    void sessions.map((s) => s.state).join();
    client.requestAccounts();
  });
  /** Bumped by Alt+G: the map panel opens its go box and focuses it. */
  let goAsked = $state(0);
  const focusedId = $derived(sessions[focused]?.id);
  /** Alt+Z: the focused pane alone; the others stay mounted and keep playing. */
  let zoomedIn = $state(false);
  /** Open or close the help, a panel over the view (C-175). */
  function toggleHelp() {
    pressPanel("help");
  }

  const offline = $derived(
    status === "open"
      ? null
      : status === "down"
        ? `gateway connection lost: retrying in ${Math.ceil(retryInMs / 1000)}s`
        : status === "refused"
          ? `refused: ${reason}`
          : "connecting to the gateway",
  );

  const sinks = new TerminalSinks();
  const client = new GatewayClient({
    url: gatewayUrl(location),
    tokens: browserStorage(),
    askToken: (why) =>
      window.prompt(`The gateway asks for its token (${why}).\nPaste it from \`wayfarer gateway --new-token\`:`),
    events: {
      sessions: (list) => {
        sessions = list;
        if (focused >= list.length) focused = 0;
        keepTerminals(list.map((s) => s.id));
        pruneCharacters(
          brain,
          list.map((s) => s.id),
        );
      },
      state: (id, state) => {
        const info = sessions.find((s) => s.id === id);
        if (info) info.state = state;
      },
      write: (id, text) => sinks.write(id, text),
      reset: (id) => sinks.reset(id),
      connection: (s, detail) => {
        if (s !== "open") {
          sheetAsked.clear();
          sheetAskedBy.clear();
        }
        status = s;
        reason = detail?.reason ?? "";
        retryInMs = detail?.retryInMs ?? 0;
      },
      error: (message) => console.warn("gateway:", message),
      character: (id, state) => applyCharacter(brain, id, state),
      characterPatch: (id, patch) => applyCharacterPatch(brain, id, patch),
      brainState: (attached) => {
        if (attached !== brain.attached) {
          const text = attached ? "brain attached" : brain.attached ? "brain left" : "no brain attached";
          addNote(dev, "brain", text, undefined, Date.now());
          devChanged();
        }
        if (attached !== brain.attached) {
          sheetAsked.clear();
          sheetAskedBy.clear();
        }
        applyBrainState(brain, attached);
      },
      loops: (loops) => {
        loopsBySession = { ...loopsBySession, [loops.session]: loops };
      },
      stats: (stats) => {
        statsBySession = { ...statsBySession, [stats.session]: stats };
      },
      fights: (f) => {
        fightsBy = { ...fightsBy, [fightsKey(f.session, f.party)]: f };
      },
      combatDetail: (detail) => {
        combatDetails = { ...combatDetails, [detailKey(detail.session, detail.window)]: detail };
      },
      spellPlan: (plan) => {
        plansBySession = { ...plansBySession, [plan.session]: plan };
        const { [plan.session]: _, ...rest } = planRefusals;
        planRefusals = rest;
      },
      gearPlan: (plan) => {
        gearPlans = { ...gearPlans, [plan.session]: plan };
        const { [plan.session]: _, ...rest } = gearRefusals;
        gearRefusals = rest;
      },
      gearDetail: (detail) => {
        gearDetails = { ...gearDetails, [detail.session]: detail };
      },
      settings: (settings) => {
        settingsBySession = { ...settingsBySession, [settings.session]: settings };
        const flee = fleeLineOf(settings.rows);
        if (flee !== undefined && fleeLines[settings.session] !== flee)
          fleeLines = { ...fleeLines, [settings.session]: flee };
      },
      mapRoom: (card) => {
        roomAsked.delete(roomCardKey(card.session, card.map, card.room));
        roomCards = keepRoomCard(roomCards, card);
      },
      mapSheet: (sheet) => {
        if (sheet.missing) {
          sheetAsked.delete(`own ${sheet.session}`);
          // A sheet this session asked for by id is not coming either: it may be asked again.
          for (const [k, by] of sheetAskedBy) {
            if (by !== sheet.session) continue;
            sheetAsked.delete(k);
            sheetAskedBy.delete(k);
          }
          sheetMissing = { ...sheetMissing, [sheet.session]: sheet.missing };
          return;
        }
        sheetAsked.delete(String(sheet.sheet));
        sheetAskedBy.delete(String(sheet.sheet));
        sheetAsked.delete(`own ${sheet.session}`);
        sheets = { ...sheets, [sheet.sheet]: indexSheet(sheet) };
        if (sheetMissing[sheet.session]) {
          const { [sheet.session]: _, ...rest } = sheetMissing;
          sheetMissing = rest;
        }
      },
      mapExit: (card) => {
        const key = exitCardKey(card.session, card.map, card.room, card.dir);
        const { [key]: _, ...rest } = exitCards;
        const keys = Object.keys(rest);
        for (const k of keys.slice(0, Math.max(0, keys.length + 1 - EXIT_CARDS_KEPT))) delete rest[k];
        exitCards = { ...rest, [key]: card };
      },
      found: (found) => {
        foundBySession = { ...foundBySession, [found.session]: found };
      },
      parties: (list) => {
        parties = list;
      },
      accounts: (list) => {
        accounts = list;
      },
      accountsSaved: (error) => {
        accountsResult = { error, at: (accountsResult?.at ?? 0) + 1 };
      },
      blessings: (list) => {
        blessings = list;
      },
      event: (id, e) => {
        addEvent(dev, id, { ...e, at: Date.now() });
        devChanged();
      },
      brainInfo: (info) => {
        if (info.started_at !== dev.info?.started_at) {
          addNote(dev, "brain", `brain ${info.build} started ${info.started_at}`, undefined, Date.now());
        }
        dev.info = { build: info.build, started_at: info.started_at, world_pack: info.world_pack };
        // Sheets are the pack's: another pack, and they are asked for again.
        const pack = info.world_pack?.hash ?? "";
        if (pack !== sheetPack) {
          if (sheetPack !== undefined) {
            sheets = {};
            sheetMissing = {};
            sheetAsked.clear();
            sheetAskedBy.clear();
          }
          sheetPack = pack;
        }
        devChanged();
      },
      notice: (kind, text, id) => {
        const why = kind === "warning" && id ? planRefusal(text) : null;
        if (id && why) {
          const { [id]: _, ...rest } = plansBySession;
          plansBySession = rest;
          planRefusals = { ...planRefusals, [id]: why };
        }
        const gearWhy = kind === "warning" && id ? gearRefusal(text) : null;
        if (id && gearWhy) gearRefusals = { ...gearRefusals, [id]: gearWhy };
        addNote(dev, kind, text, id, Date.now());
        devChanged();
      },
      brainLagged: (missed) => {
        addNote(dev, "brain", `brain lagged: ${missed} messages dropped; asked for state again`, undefined, Date.now());
        devChanged();
      },
    },
  });

  onMount(() => {
    client.connect();
    return () => client.close();
  });

  function browserStorage(): TokenStore | undefined {
    try {
      const storage = window.localStorage;
      storage.getItem("wayfarer.probe");
      return storage;
    } catch {
      return undefined;
    }
  }

  // The page's keys (lib/keys.ts, KEY_ROWS): the panels' and views' Alt keys, Esc and ? for the
  // panel over the view, Alt+G on the map's go box, Alt+1..Alt+6 focus a card or pane, Alt+Z a
  // pane alone, Ctrl+K keys mode, Ctrl +/-/0 the focused pane's font, F9 and F10 its bot, Shift+F9
  // every bot. Captured before xterm sees them.
  function onkeydown(e: KeyboardEvent) {
    const alt = e.altKey && !e.ctrlKey && !e.metaKey;
    if (alt && e.code === GEAR_CODE) {
      e.preventDefault();
      pressPanel("gear");
      return;
    }
    if (menuOpen && e.key === "Escape") return; // The top bar's menu closes; nothing else.
    if (overPanel && !e.altKey && !e.ctrlKey && !e.metaKey) {
      // A panel over the view (C-175) closes with Esc, or Help with ? again; in a text box of
      // its own, Esc leaves the box first, so an edit is not thrown away by one key.
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        if (inOtherTextField(e.target)) (e.target as HTMLElement).blur();
        else overPanel = null;
        return;
      }
      if (overPanel === "help" && e.key === HELP_KEY && !inOtherTextField(e.target)) {
        // Not on to an input line, whose ? would open Help again.
        e.preventDefault();
        e.stopPropagation();
        overPanel = null;
        return;
      }
    }
    if (
      mapOpen &&
      e.key === "Escape" &&
      !e.altKey &&
      !e.ctrlKey &&
      !e.metaKey &&
      !e.shiftKey &&
      e.target instanceof Element &&
      // Inside the map its own Esc closes a card first; a terminal (Keys) sends Esc to the
      // game; a text box of its own leaves the box first.
      !e.target.closest("section[aria-label='Map'], .xterm") &&
      !inOtherTextField(e.target)
    ) {
      // The map closes with Esc wherever the focus is, as its Esc button says.
      e.preventDefault();
      mapOpen = false;
      return;
    }
    if (e.key === PAUSE_ALL_KEY && e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      pressPauseAll();
      return;
    }
    if ((e.key === PAUSE_KEY || e.key === START_KEY) && !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
      e.preventDefault();
      const id = sessions[focused]?.id;
      const action = id && brain.attached ? botKeyAction(e.key, brain.characters[id]?.bot) : null;
      if (id && action) client.botControl(id, action);
      return;
    }
    if (alt && e.code === STATS_PANEL_CODE) {
      // The Combat view on the focused character (C-173).
      e.preventDefault();
      overPanel = null;
      view = "combat";
      return;
    }
    if (alt && e.code === SETTINGS_PANEL_CODE) {
      // The settings view on the focused character (C-174).
      e.preventDefault();
      openSettings();
      return;
    }
    if (alt && e.code === MAP_PANEL_CODE) {
      e.preventDefault();
      toggleMap();
      return;
    }
    const panel: OverPanel | null =
      e.code === PARTIES_PANEL_CODE
        ? "parties"
        : e.code === BLESSINGS_PANEL_CODE
          ? "blessings"
          : e.code === ACCOUNTS_PANEL_CODE
            ? "accounts"
            : e.code === DEV_PANEL_CODE
              ? "dev"
              : null;
    if (alt && panel) {
      // Parties, Blessings, Accounts and Dev open over the view (C-175); again closes.
      e.preventDefault();
      pressPanel(panel);
      return;
    }
    if (alt && e.code === GO_CODE) {
      e.preventDefault();
      openMap(true);
      return;
    }
    if (alt && e.code === BOSS_MODE_CODE) {
      e.preventDefault();
      const id = sessions[focused]?.id;
      const bot = id && brain.attached ? brain.characters[id]?.bot : undefined;
      if (id && bot) {
        const on = !(bot.boss_mode ?? false);
        for (const s of partySessions(parties ?? [], id)) client.setBossMode(s, on);
      }
      return;
    }
    if (alt && e.code === ZOOM_TILE_CODE) {
      e.preventDefault();
      zoomedIn = !zoomedIn;
      return;
    }
    if (
      view === "play" &&
      e.ctrlKey &&
      !e.altKey &&
      !e.metaKey &&
      !e.shiftKey &&
      e.code === KEYS_MODE_CODE &&
      !inOtherTextField(e.target)
    ) {
      e.preventDefault();
      const id = sessions[focused]?.id;
      keysId = keysId === null && id ? id : null;
      return;
    }
    if (alt && FOCUS_TILE_CODE.test(e.code)) {
      // Alt+n is the nth pane on screen (Play) or card (Command; Damage and Combat count as
      // Command and show that character), as `n:` on the input line is.
      const n = Number(e.code.slice(5)) - 1;
      const id = view === "play" ? shownPanes[n] : commandIds[n];
      if (id) {
        e.preventDefault();
        if (view === "play") focusPane(id);
        else focusCard(id);
        // Damage and Combat show that character too, as before they had pills of their own.
        if ((view === "damage" || view === "combat") && !kept.follow) {
          const g = groupOf(scopeGroups(sessions, brain.attached ? (parties ?? []) : [], names), id);
          if (g) kept.scope = g.party ? { group: g.key, member: id } : { group: g.key };
        }
      }
      return;
    }
    const id = sessions[focused]?.id;
    if (!id || !e.ctrlKey || e.altKey || e.metaKey) return;
    const step = ZOOM_IN_KEYS.includes(e.key)
      ? 1
      : ZOOM_OUT_KEYS.includes(e.key)
        ? -1
        : ZOOM_RESET_KEYS.includes(e.key)
          ? 0
          : null;
    if (step === null) return;
    e.preventDefault();
    if (zoomedIn) fullZooms[id] = step === 0 ? 0 : (fullZooms[id] ?? 0) + step;
    else zooms[id] = step === 0 ? 0 : (zooms[id] ?? 0) + step;
  }
</script>

<svelte:window onkeydowncapture={onkeydown} />

{#snippet panelBody(panel: string)}
  <!-- The panels over the view (C-175). -->
  {#if panel === "parties"}
    <PartiesPanel
      {sessions}
      {parties}
      attached={brain.attached}
      characters={brain.characters}
      onsave={(party) => client.saveParty(party)}
      ondelete={(id) => client.deleteParty(id)}
      onresync={(id) => client.resyncParties(id)}
      onsend={(ids, text) => ids.forEach((id) => client.sendLine(id, text))}
      onsysgoto={(id, town) => client.sysGoto(id, town)}
    />
  {:else if panel === "blessings"}
    <BlessingsPanel
      {sessions}
      {blessings}
      attached={brain.attached}
      onsave={(session, spells, onOthers) => client.saveBlessings(session, spells, onOthers)}
    />
  {:else if panel === "accounts"}
    <AccountsPanel
      {accounts}
      {sessions}
      result={accountsResult}
      onsave={(list) => client.saveAccounts(list)}
    />
  {:else if panel === "dev"}
    <DevPanel
      session={sessions[focused]}
      log={dev}
      tick={devTick}
      character={focusedId ? brain.characters[focusedId] : undefined}
      attached={brain.attached}
      bind:tab={devPrefs.tab}
      onresync={(id) => client.resync(id)}
    />
  {/if}
{/snippet}

{#snippet gear()}
  <GearPlanner
    {sessions}
    initial={focusedId}
    characters={brain.characters}
    attached={brain.attached}
    plans={gearPlans}
    details={gearDetails}
    refusals={gearRefusals}
    storage={browserStorage()}
    onplan={(req) => client.requestGearPlan(req)}
    ondetail={(req) => client.requestGearDetail(req)}
    onclose={() => {
      if (overPanel === "gear") overPanel = null;
    }}
  />
{/snippet}

{#snippet roster()}
  <div class="roster">
    <Roster
      {sessions}
      parties={brain.attached ? (parties ?? []) : []}
      characters={brain.attached ? brain.characters : null}
      {focused}
      onfocus={(i) => focusPane(sessions[i]?.id)}
      shown={shownPanes}
      ontoggle={togglePaneOf}
    />
    <div class="presets" role="group" aria-label="Who is on screen">
      {#each PRESETS as p (p.preset)}
        <button title={p.title} onclick={() => pickPreset(p.preset)}>{p.label}</button>
      {/each}
    </div>
  </div>
{/snippet}

<Shell side={view === "play" ? roster : undefined}>
  {#snippet bar()}
    <TopBar
      {expRate}
      history={expHistory}
      now={sampledAt}
      {pauseLabel}
      {pauseDisabled}
      {status}
      active={activeMenu}
      {view}
      onview={(v) => {
        view = v;
        overPanel = null;
      }}
      onpauseall={pressPauseAll}
      onmenu={openFromMenu}
      bind:open={menuOpen}
    />
  {/snippet}
  {#if oldPageNotice}
    <p class="notice" role="status" aria-label="The old page">
      {OLD_PAGE_NOTICE}
      <button
        onclick={() => {
          setTheme("classic");
          oldPageNotice = false;
        }}>Use Classic</button
      >
      <button aria-label="Close the notice" onclick={() => (oldPageNotice = false)}>×</button>
    </p>
  {/if}
  <div class="body" bind:clientWidth={bodyW} bind:clientHeight={bodyH}>
    <!-- The view and the map; `inert` under a panel (`display: contents`, so it lays out as
         though it were not there). -->
    <div class="view" use:inertWhile={underPanel}>
    {#if view === "command"}
      <Command
        {sessions}
        characters={brain.attached ? brain.characters : null}
        parties={brain.attached ? (parties ?? []) : []}
        {names}
        focusedId={sessions[focused]?.id}
        order={commandIds}
        {client}
        log={dev}
        tick={devTick}
        stats={statsBySession}
        {fleeLines}
        {roomCards}
        {histories}
        {offline}
        onfocus={focusCard}
        onplay={playAlone}
        onmap={(id) => {
          focusCard(id);
          openMap();
        }}
        onroute={(id) => {
          // As Alt+G: the map on its loops and Go to box.
          focusCard(id);
          openMap(true);
        }}
        onhelp={toggleHelp}
      />
    {:else if view === "settings"}
      <Settings
        {sessions}
        focusedId={sessions[focused]?.id}
        characters={brain.attached ? brain.characters : null}
        settings={settingsBySession}
        attached={brain.attached}
        {offline}
        bind:section={settingsSection}
        onfocus={focusCard}
        onrequest={(id, layer) => client.requestSettings(id, layer)}
        onsave={(id, layer, changes) => client.saveSettings(id, layer, changes)}
        onrule={(id, pattern, rule) => client.setMonsterRule(id, pattern, rule)}
        onattackspell={(id, spell) => client.setAttackSpell(id, spell)}
        onareaspell={(id, spell) => client.setAreaSpell(id, spell)}
        oncollect={(id, items) => client.setCollectItems(id, items)}
        blessings={brain.attached ? blessings : undefined}
        parties={brain.attached ? parties : undefined}
        onpanel={(p) => pressPanel(p)}
      />
    {:else if view === "combat"}
      <Combat
        {sessions}
        parties={brain.attached ? (parties ?? []) : []}
        {names}
        characters={brain.attached ? brain.characters : null}
        focusedId={sessions[focused]?.id}
        {client}
        details={combatDetails}
        fights={fightsBy}
        stats={statsBySession}
        live={status === "open" && !!brain.attached}
        {offline}
        scope={kept.scope}
        follow={kept.follow}
        bind:window={kept.window}
        onscope={pickScope}
        onfollow={(on) => (kept.follow = on)}
        onplay={showInPlay}
      />
    {:else if view === "damage"}
      <Damage
        {sessions}
        parties={brain.attached ? (parties ?? []) : []}
        {names}
        characters={brain.attached ? brain.characters : null}
        focusedId={sessions[focused]?.id}
        {client}
        fights={fightsBy}
        stats={statsBySession}
        live={status === "open" && !!brain.attached}
        {offline}
        scope={kept.scope}
        follow={kept.follow}
        bind:when={kept.when}
        bind:units={kept.units}
        onscope={pickScope}
        onfollow={(on) => (kept.follow = on)}
        onplay={showInPlay}
      />
    {:else}
      <Play
        {sessions}
        shown={shownPanes}
        {order}
        focusedId={sessions[focused]?.id}
        characters={brain.attached ? brain.characters : null}
        parties={brain.attached ? (parties ?? []) : []}
        {names}
        plans={plansBySession}
        {planRefusals}
        {offline}
        {client}
        {sinks}
        {zooms}
        {fullZooms}
        alone={zoomedIn}
        {keysId}
        {histories}
        views={paneViews}
        onview={chooseView}
        log={dev}
        tick={devTick}
        onfocus={focusPane}
        onhide={togglePaneOf}
        onalone={() => (zoomedIn = !zoomedIn)}
        onmap={(id) => {
          focusPane(id);
          openMap();
        }}
        onroute={(id) => {
          // As Alt+G: the map on its loops and Go to box.
          focusPane(id);
          openMap(true);
        }}
        onhelp={toggleHelp}
        onsettings={(id) => openSettings(id)}
        onkeys={(id) => {
          if (id) focusPane(id);
          keysId = id;
        }}
      />
    {/if}
    {#if mapOpen}
      <MapDock
        place={mapPlace}
        viewW={bodyW}
        viewH={bodyH}
        onplace={(p) => {
          mapPlace = p;
          saveMapPlace(browserStorage(), p);
        }}
      >
        {#snippet children(onheaderdown)}
          <MapPanel2
            session={sessions[focused]}
            character={focusedId ? brain.characters[focusedId] : undefined}
            attached={brain.attached}
            mode={mapPlace.mode}
            onmode={(mode) => {
              mapPlace = { ...mapPlace, mode };
              saveMapPlace(browserStorage(), mapPlace);
            }}
            onclose={() => (mapOpen = false)}
            {onheaderdown}
            {sheets}
            missing={focusedId ? sheetMissing[focusedId] : undefined}
            onsheet={askSheet}
            {roomCards}
            onroomcard={askRoomCard}
            {exitCards}
            onexitcard={(id, map, room, dir) => client.requestMapExit(id, map, room, dir)}
            onwalk={(id, map, room, stopShort) => client.walkTo(id, map, room, stopShort)}
            onstop={(id) => client.walkStop(id)}
            loops={focusedId ? loopsBySession[focusedId] : undefined}
            onloops={(id, radius, query, limit) => client.requestLoops(id, radius ?? LOOP_RADIUS, query, limit)}
            onwalkloop={(id, loop) => client.walkLoop(id, loop)}
            onrunloop={(id, loop, skip) => client.runLoop(id, loop, skip)}
            onsaveloop={(id, name, base, stops) => client.saveLoop(id, name, base, stops)}
            ondeleteloop={(id, loop) => client.deleteLoop(id, loop)}
            found={focusedId ? foundBySession[focusedId] : undefined}
            onfind={(id, query) => client.find(id, query)}
            {goAsked}
            following={followingName(parties ?? [], focusedId, names)}
          />
        {/snippet}
      </MapDock>
    {/if}
    </div>
    {#if overPanel && overPanel !== "gear"}
      {@const spec = OVER_PANELS.find((p) => p.panel === overPanel)!}
      <Panel
        title={spec.title}
        keys={spec.keys}
        sessions={spec.character ? sessions : undefined}
        focusedId={sessions[focused]?.id}
        onfocus={(id) => (view === "play" ? focusPane(id) : focusCard(id))}
        onclose={() => (overPanel = null)}
      >
        {#if overPanel === "help"}
          <Help />
        {:else}
          {@render panelBody(overPanel)}
        {/if}
      </Panel>
    {/if}
    {#if overPanel === "gear"}
      <!-- Over the view, which stays mounted underneath; focus comes in, as into the panels
           (shell/Panel.svelte). -->
      <div class="layer" tabindex="-1" use:takeFocus>
        {@render gear()}
      </div>
    {/if}
  </div>
</Shell>

<style>
  .roster {
    display: flex;
    flex-direction: column;
    min-height: 100%;
  }
  .presets {
    margin-top: auto;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 4px;
    padding: 8px 6px;
    border-top: var(--border-panel) var(--line);
  }
  .presets button {
    font: inherit;
    font-size: var(--size-small);
    padding: 4px 0;
    color: var(--text);
    background: transparent;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .presets button:hover {
    background: var(--surface-hover);
  }
  /* The gear planner fills the body, over the panes' own layers, as the panels do
     (shell/Panel.svelte). */
  .layer {
    display: block;
    position: absolute;
    inset: 0;
    z-index: 26;
    outline: none;
  }
  .view {
    display: contents;
  }
  .notice {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0;
    padding: 6px 12px;
    color: var(--text);
    background: var(--surface-raised);
    border-bottom: var(--border-panel) var(--line);
    font-family: var(--font-ui);
    font-size: var(--size-text);
  }
  .notice button {
    font: inherit;
    padding: 2px 8px;
    color: var(--text);
    background: transparent;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .notice button:hover {
    background: var(--surface-hover);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    position: relative;
  }
</style>
