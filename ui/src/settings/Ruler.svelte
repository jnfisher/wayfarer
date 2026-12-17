<script lang="ts">
  // A ruler of the settings view (C-174): the HP lines or the mana lines as marks on one bar
  // from 0 to 100%, dragged or moved with the arrow keys. A mark stops at a line it may not
  // cross where the brain enforces an order (flee < rest below <= rest until), so the order is
  // shown before it is broken; a line that is off is listed as off, not drawn at zero.
  import { onDestroy, untrack } from "svelte";
  import { current, dragTo, lineOff, markLimits, placeTags, type Ruler } from "../lib/settings";
  import type { SettingRow } from "../proto";

  let {
    ruler,
    rows,
    layer = "character",
    owner,
    onset,
  }: {
    ruler: Ruler;
    /** Every row (the limits and the off switches are read from the others). */
    rows: SettingRow[];
    /** The file being edited: its lines are limited only where they move the value in force. */
    layer?: string;
    /** Whose settings these are (the session): a value on its way is theirs alone. */
    owner?: string;
    /** Set a line to a per cent. */
    onset: (key: string, value: number) => void;
  } = $props();

  let bar = $state<HTMLDivElement | undefined>();
  /** The mark being dragged and where it is now. */
  let drag = $state<{ key: string; value: number } | null>(null);
  /** Values sent and not yet shown back by the brain, per line: a quick second press of an
   * arrow key steps on from the first instead of sending the same value again. A value is
   * dropped once the rows show it, or after a while (a refused one never shows). */
  let pending = $state<Record<string, number>>({});
  const PENDING_MS = 2000;
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  onDestroy(() => timers.forEach((t) => clearTimeout(t)));
  // Another character or layer: a value on its way to the last one is not shown, or stepped
  // from, on this one (the ruler stays mounted as the focus or the layer changes).
  const whose = $derived(`${owner}:${layer}`);
  let lastWhose: string | undefined;
  $effect(() => {
    const now = whose;
    if (lastWhose === undefined || lastWhose === now) {
      lastWhose = now;
      return;
    }
    lastWhose = now;
    untrack(() => {
      timers.forEach((t) => clearTimeout(t));
      timers.clear();
      if (Object.keys(pending).length > 0) pending = {};
      drag = null;
    });
  });

  function send(key: string, value: number) {
    pending = { ...pending, [key]: value };
    clearTimeout(timers.get(key));
    timers.set(
      key,
      setTimeout(() => {
        timers.delete(key);
        const { [key]: _, ...rest } = pending;
        pending = rest;
      }, PENDING_MS),
    );
    onset(key, value);
  }

  // New rows: a pending value they show is no longer pending.
  $effect(() => {
    const now = rows;
    untrack(() => {
      const keep = Object.entries(pending).filter(([k, v]) => {
        const row = now.find((r) => r.key === k);
        return row !== undefined && current(row) !== v;
      });
      if (keep.length !== Object.keys(pending).length) pending = Object.fromEntries(keep);
    });
  });

  const marks = $derived(
    ruler.lines.flatMap((l) => {
      const row = rows.find((r) => r.key === l.key);
      if (!row || row.kind.kind !== "int") return [];
      const v = current(row);
      if (typeof v !== "number") return [];
      const off = lineOff(rows, l.key);
      const value = drag?.key === l.key ? drag.value : (pending[l.key] ?? v);
      return [{ ...l, row, value, off, limits: markLimits(rows, l.key, layer) }];
    }),
  );
  const on = $derived(marks.filter((m) => !m.off));
  let width = $state(600);
  const tag = (m: (typeof marks)[number]) => `${m.short} ${m.value}%`;
  /** Each tag's side and lane, so none covers another. */
  const places = $derived(placeTags(on.map((m) => ({ key: m.key, value: m.value, text: tag(m), side: m.side })), width));
  const lanes = (side: "above" | "below") => Math.max(1, ...on.filter((m) => places[m.key]?.side === side).map((m) => places[m.key].lane + 1));
  const off = $derived(marks.filter((m) => m.off));

  function fraction(x: number): number {
    const r = bar?.getBoundingClientRect();
    if (!r || r.width <= 0) return 0;
    return Math.max(0, Math.min(1, (x - r.left) / r.width));
  }

  function down(e: PointerEvent, key: string, value: number) {
    e.preventDefault();
    (e.currentTarget as HTMLElement).focus();
    drag = { key, value };
  }

  function move(e: PointerEvent) {
    if (!drag) return;
    drag = { key: drag.key, value: dragTo(rows, drag.key, fraction(e.clientX), layer) };
  }

  function up() {
    if (!drag) return;
    const { key, value } = drag;
    drag = null;
    const row = rows.find((r) => r.key === key);
    if (row && (pending[key] ?? current(row)) !== value) send(key, value);
  }

  function keydown(e: KeyboardEvent, key: string, value: number) {
    const { min, max } = markLimits(rows, key, layer);
    const step: Record<string, number> = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -10, PageUp: 10 };
    let next: number;
    if (e.key in step) next = value + step[e.key];
    else if (e.key === "Home") next = min;
    else if (e.key === "End") next = max;
    else return;
    e.preventDefault();
    next = Math.max(min, Math.min(max, next));
    if (next !== value) send(key, next);
  }

  /** What the mark's tooltip says, its limits among them. */
  function title(m: (typeof marks)[number]): string {
    const row = m.row;
    const range = row.kind.kind === "int" ? [row.kind.min, row.kind.max] : [0, 100];
    const narrowed = m.limits.min > range[0] || m.limits.max < range[1];
    return `${row.label}: ${m.value}%. Drag it, or the arrow keys.${narrowed ? ` It stays between ${m.limits.min}% and ${m.limits.max}% here, so the lines keep their order.` : ""}`;
  }
</script>

<svelte:window onpointermove={move} onpointerup={up} onpointercancel={up} />

<div class="ruler" data-ruler={ruler.id}>
  <div class="top">
    <span class="title">{ruler.title}</span>
    <span class="note">{ruler.note}</span>
  </div>
  <div class="track" bind:clientWidth={width}>
    <div class="labels above" style:height="{lanes('above') * 16}px">
      {#each on.filter((m) => places[m.key]?.side === "above") as m (m.key)}
        <span class="tag" style:left="{m.value}%" style:bottom="{places[m.key].lane * 16}px" style:color="var(--state-{m.tone})">{tag(m)}</span>
      {/each}
    </div>
    <div class="bar" class:mana={ruler.id === "mana"} bind:this={bar}>
      {#each on as m (m.key)}
        <span
          class="mark"
          class:dragging={drag?.key === m.key}
          role="slider"
          tabindex="0"
          aria-label={m.row.label}
          aria-valuemin={m.limits.min}
          aria-valuemax={m.limits.max}
          aria-valuenow={m.value}
          aria-valuetext={`${m.value}%`}
          data-line={m.key}
          title={title(m)}
          style:left="{m.value}%"
          style:background="var(--state-{m.tone})"
          onpointerdown={(e) => down(e, m.key, m.value)}
          onkeydown={(e) => keydown(e, m.key, m.value)}
        ></span>
      {/each}
    </div>
    <div class="labels below" style:height="{lanes('below') * 16}px">
      {#each on.filter((m) => places[m.key]?.side === "below") as m (m.key)}
        <span class="tag" style:left="{m.value}%" style:top="{places[m.key].lane * 16}px" style:color="var(--state-{m.tone})">{tag(m)}</span>
      {/each}
    </div>
  </div>
  {#if off.length > 0}
    <div class="off">
      off:
      {#each off as m, i (m.key)}<span title={m.row.label}>{m.short} ({m.off})</span>{i < off.length - 1 ? ", " : ""}{/each}
    </div>
  {/if}
</div>

<style>
  .ruler {
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    padding: 8px 14px 6px;
    min-width: 0;
  }
  .top {
    display: flex;
    gap: 10px;
    align-items: baseline;
    font-size: var(--size-small);
  }
  .title {
    font-weight: 600;
    color: var(--text-strong);
    flex: none;
  }
  .note {
    color: var(--text-dim);
    flex: 1;
    text-align: right;
  }
  .track {
    margin: 0 4px;
  }
  .labels {
    position: relative;
    font-size: var(--size-small);
  }
  .tag {
    position: absolute;
    transform: translateX(-50%);
    white-space: nowrap;
    font-weight: 600;
  }
  .bar {
    position: relative;
    height: 10px;
    margin: 2px 0;
    border-radius: var(--radius-small);
    background: linear-gradient(to right, var(--state-danger), var(--state-warning), var(--state-good));
    opacity: 0.9;
  }
  .bar.mana {
    background: linear-gradient(to right, var(--surface-inset), var(--state-mana));
  }
  .mark {
    position: absolute;
    top: -5px;
    width: 4px;
    height: 20px;
    margin-left: -2px;
    border-radius: var(--radius-small);
    cursor: ew-resize;
    box-shadow: 0 0 0 1px var(--surface-page);
    touch-action: none;
  }
  .mark:focus-visible,
  .mark.dragging {
    outline: 2px solid var(--text-strong);
    outline-offset: 1px;
  }
  .off {
    font-size: var(--size-small);
    color: var(--text-dim);
    margin-top: 2px;
  }
</style>
