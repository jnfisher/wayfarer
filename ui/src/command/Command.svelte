<script lang="ts">
  // The Command view (C-170, docs/web-ui.md "Command"): a card for every character in a frame
  // per party, and for the character in focus its room, its party's log and its attacks, with
  // Play's input line under them. App.svelte keeps the focus and what the brain answered; this
  // lays them out, and sends what is typed and clicked.
  import Card from "./Card.svelte";
  import PartyFrame from "./PartyFrame.svelte";
  import RoomBar from "./RoomBar.svelte";
  import PartyLog from "./PartyLog.svelte";
  import Attacks from "./Attacks.svelte";
  import InputLine from "../play/InputLine.svelte";
  import { paneControls, sendPane, type PaneSend } from "../lib/bot";
  import {
    cardAlert,
    commandGroups,
    elementsBySpell,
    partyLog,
    roomCardAt,
    type CardAlert,
    type LogEvent,
  } from "../lib/command";
  import type { GatewayClient } from "../lib/gateway";
  import { Outbox, type Histories } from "../lib/input";
  import { followingName, partyOf, partySessions, type Names } from "../lib/parties";
  import { readLine, targetsOf, type Reach } from "../lib/panes";
  import { eventsVersion } from "../lib/reader";
  import type { DevLog } from "../lib/state";
  import type { Stats } from "../lib/stats";
  import type { CharacterState, MapRoomCard, PartyStatus, SessionInfo } from "../proto";

  let {
    sessions,
    characters,
    parties,
    names,
    focusedId,
    order,
    client,
    log,
    tick,
    stats,
    fleeLines,
    roomCards,
    histories,
    offline,
    onfocus,
    onplay,
    onmap,
    onroute,
    onhelp,
  }: {
    sessions: SessionInfo[];
    /** The brain's snapshots; null with no brain attached. */
    characters: Record<string, CharacterState> | null;
    parties: PartyStatus[];
    names: Names;
    focusedId: string | undefined;
    /** The cards' ids in the view's order (`commandOrder`), as App counts Alt+n. */
    order: string[];
    client: GatewayClient;
    /** The events and notices the page holds; not reactive: `tick` says when they changed. */
    log: DevLog;
    tick: number;
    /** The brain's last `stats` per character: the attacks and the spells' elements. */
    stats: Record<string, Stats>;
    /** Each character's flee line (`health.flee_below_hp`), where the page has it. */
    fleeLines: Record<string, number>;
    /** The room cards, by character and room (C-163, `roomCardKey`). */
    roomCards: Record<string, MapRoomCard>;
    histories: Histories;
    offline: string | null;
    onfocus: (id: string) => void;
    /** A double click: Play on this character alone. */
    onplay: (id: string) => void;
    onmap: (id: string) => void;
    /** Route… with no route: the map on its loops and Go to box. */
    onroute: (id: string) => void;
    onhelp: () => void;
  } = $props();

  const byId = $derived(new Map(sessions.map((s) => [s.id, s])));
  const chars = $derived(characters ?? {});

  const alerts = $derived.by(() => {
    const out: Record<string, CardAlert | null> = {};
    for (const s of sessions) {
      const member = partyOf(parties, s.id)?.member;
      out[s.id] = cardAlert(s, characters ? (characters[s.id] ?? {}) : null, fleeLines[s.id], member);
    }
    return out;
  });
  const groups = $derived(commandGroups(sessions, parties, chars, names, alerts));

  const focused = $derived(focusedId && byId.has(focusedId) ? focusedId : undefined);
  const focusedInfo = $derived(focused ? byId.get(focused) : undefined);
  const fc = $derived(focused ? characters?.[focused] : undefined);
  const following = $derived(followingName(parties, focused, names));

  /** The pane's controls for the focused card (C-168), as its pane would show them. */
  const controls = $derived(
    focusedInfo
      ? paneControls(
          fc?.bot,
          { session: focusedInfo.id, sessions: partySessions(parties, focusedInfo.id), follower: following !== null },
          { state: focusedInfo.state, server: focusedInfo.server, brain: characters !== null },
          true,
          { errand: fc?.errand ?? undefined, places: fc?.places ?? [], following, alone: false },
        )
      : null,
  );

  function send(sends: PaneSend[]) {
    sendPane(client, sends, () => focused && onroute(focused));
  }

  // The focused character's party, in the view's order: whose lines the log merges. Kept as a
  // string so an HP tick, which builds the cards again, does not build the log again.
  const memberKey = $derived(
    focused
      ? order
          .filter((id) => partySessions(parties, focused).includes(id))
          .map((id) => `${id}\t${byId.get(id)?.name ?? id}`)
          .join("\n")
      : "",
  );
  const members = $derived(
    memberKey
      ? memberKey.split("\n").map((l) => {
          const [id, name] = l.split("\t");
          return { id, name };
        })
      : [],
  );
  const elements = $derived(elementsBySpell(members.map((m) => stats[m.id]?.combat)));

  /** The most recent events of each member the log reads. */
  const RECENT = 600;
  // `tick` moves for any character's events; the log is built again only when its members'
  // did (their newest event or notice).
  function lastNote(id: string): number {
    const notes = log.notes[id];
    return notes?.length ? notes[notes.length - 1].id : 0;
  }
  const version = $derived.by(() => {
    void tick;
    return members
      .map((m) => `${eventsVersion(log.events[m.id])}.${lastNote(m.id)}`)
      .join(",");
  });
  const entries = $derived.by(() => {
    void version;
    const events: Record<string, LogEvent[]> = {};
    for (const m of members) events[m.id] = (log.events[m.id] ?? []).slice(-RECENT);
    return partyLog(members, events, log.notes, elements);
  });

  const card = $derived(roomCardAt(roomCards, focused, fc?.position));

  // The input line: Play's, to the focused character; `2:` is the second card.
  let reach = $state<Reach>("focused");
  let line = $state("");
  let inputLine: InputLine | undefined = $state();
  const targetContext = $derived({
    shown: order,
    focused,
    order,
    parties,
    inRealm: sessions.filter((s) => s.state === "realm").map((s) => s.id),
  });
  const read = $derived(readLine(line, order.length, sessions));
  /** Who a line goes to: "every card" skips the cards with no connection to send on. */
  function targetIds(r: typeof read): string[] {
    const ids = targetsOf(r.address, reach, targetContext);
    if (r.address || reach !== "shown") return ids;
    return ids.filter((id) => {
      const state = byId.get(id)?.state;
      return state !== "closed" && state !== "lost";
    });
  }
  const targets = $derived(targetIds(read).map((id) => ({ id, name: byId.get(id)?.name ?? id })));
  const hint = $derived(
    targets.length === 0
      ? "Nobody to send to: the line stays until you choose who"
      : `A move you type ends ${targets.map((t) => t.name).join(", ")}'s loop or Go to; other lines go beside the bot`,
  );
  const outbox = new Outbox();
  function sendLine(typed: string, keypad = false): boolean {
    const r = readLine(typed, order.length, sessions);
    const ids = targetIds(r);
    if (ids.length === 0) return false;
    outbox.lines(ids, r.text, (id, text) => client.sendLine(id, text));
    if (!keypad) for (const id of ids) histories.of(id).push(r.text);
    return true;
  }
  $effect(() => {
    void focused;
    inputLine?.focus();
  });
</script>

<div class="command">
  <div class="frames">
    {#each groups as g (g.key)}
      <PartyFrame group={g}>
        {#each g.cards as slot (slot.id)}
          <Card
            {slot}
            character={characters ? (characters[slot.id] ?? {}) : null}
            alert={alerts[slot.id] ?? null}
            focused={slot.id === focused}
            controls={slot.id === focused ? controls : null}
            onsend={send}
            onfocus={() => onfocus(slot.id)}
            onplay={() => onplay(slot.id)}
          />
        {/each}
      </PartyFrame>
    {:else}
      <p class="empty">{offline ?? "No characters yet: add them in Accounts (Alt+A)."}</p>
    {/each}
  </div>
  {#if focusedInfo}
    <div class="lower">
      <div class="left">
        <RoomBar name={focusedInfo.name} character={fc} {card} onmap={() => onmap(focusedInfo.id)} />
        <PartyLog
          {entries}
          empty={members.length > 1
            ? "Nothing from the party yet: kills, exp, blows taken, casts, heals, loot and the brain's notices show here as they come."
            : "Nothing yet: kills, exp, blows taken, casts, heals, loot and the brain's notices show here as they come."}
        />
      </div>
      <aside class="right">
        <Attacks name={focusedInfo.name} character={fc} combat={stats[focusedInfo.id]?.combat} />
      </aside>
    </div>
  {:else}
    <p class="empty grow">Click a card, or Alt+1 to Alt+6, to see that character's room, its party's log and its attacks.</p>
  {/if}
  <InputLine
    bind:this={inputLine}
    bind:line
    focusedId={focused}
    {histories}
    {reach}
    reachLabels={{ focused: "focused card", shown: "every card" }}
    {targets}
    prefixed={read.address !== null}
    {hint}
    keysName={null}
    sent={[]}
    onreach={(r) => (reach = r)}
    onsend={sendLine}
    {onhelp}
    onleavekeys={() => {}}
  />
</div>

<style>
  .command {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--surface-page);
  }
  .frames {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 8px;
    max-height: 60%;
    overflow-y: auto;
    border-bottom: var(--border-panel) var(--line);
  }
  .lower {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .left {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .right {
    flex: 0 0 380px;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--surface-panel);
    border-left: var(--border-panel) var(--line);
  }
  .empty {
    margin: 1em;
    font-family: var(--font-ui);
    color: var(--text-dim);
  }
  .grow {
    flex: 1;
  }
</style>
