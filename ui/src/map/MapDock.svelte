<script lang="ts">
  // Where the new map panel sits (C-171): popped over the view, moved by its header and sized
  // from its corner, or pinned on the right with the view making room, sized from its left
  // edge. The place and the sizes are kept in the browser (lib/map-panel.ts).
  import type { Snippet } from "svelte";
  import { fitOver, fitPinned, MIN_H, MIN_W, type MapPlace } from "../lib/map-panel";

  interface Props {
    place: MapPlace;
    /** The view's size (the pinned panel's included), which the panel is kept inside. */
    viewW: number;
    viewH: number;
    /** The place changed by hand (a move or a resize, at its end). */
    onplace: (place: MapPlace) => void;
    /** The panel, given what its header calls on a press. */
    children: Snippet<[(e: PointerEvent) => void]>;
  }

  let { place, viewW, viewH, onplace, children }: Props = $props();

  // A drag under way: what it changes, where it started and the box then.
  let drag = $state<{ what: "move" | "size" | "pinned"; x: number; y: number; from: MapPlace } | null>(null);
  let live = $state<MapPlace | null>(null);
  const shown = $derived(live ?? place);
  const over = $derived(fitOver(shown.over, viewW, viewH));
  const pinnedW = $derived(fitPinned(shown.pinnedW, viewW));

  function start(what: "move" | "size" | "pinned", e: PointerEvent) {
    if (e.button !== 0) return;
    // Not from a button in the header.
    if (what === "move" && (e.target as HTMLElement).closest("button, input, a")) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    // From where it is shown: the place kept may lie outside a view that has since shrunk.
    const kept = structuredClone($state.snapshot(place));
    drag = { what, x: e.clientX, y: e.clientY, from: { ...kept, over: fitOver(kept.over, viewW, viewH), pinnedW: fitPinned(kept.pinnedW, viewW) } };
    live = drag.from;
  }

  function onpointermove(e: PointerEvent) {
    if (!drag) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    const f = drag.from;
    if (drag.what === "move") live = { ...f, over: { ...f.over, x: f.over.x + dx, y: f.over.y + dy } };
    else if (drag.what === "size") live = { ...f, over: { ...f.over, w: Math.max(MIN_W, f.over.w + dx), h: Math.max(MIN_H, f.over.h + dy) } };
    else live = { ...f, pinnedW: Math.max(MIN_W, f.pinnedW - dx) };
  }

  /** The drag's end: let go, or the pointer taken away (cancelled, capture lost). */
  function end() {
    if (!drag || !live) return;
    const next: MapPlace = { ...live, over: fitOver(live.over, viewW, viewH) };
    drag = null;
    live = null;
    onplace(next);
  }
</script>

<svelte:window {onpointermove} onpointerup={end} onpointercancel={end} onlostpointercapture={end} />

{#if shown.mode === "over"}
  <div class="dock over" style:left="{over.x}px" style:top="{over.y}px" style:width="{over.w}px" style:height="{over.h}px">
    {@render children((e) => start("move", e))}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="grip" title="Drag to size the map" onpointerdown={(e) => start("size", e)}></div>
  </div>
{:else}
  <div class="dock pinned" style:width="{pinnedW}px">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="edge" title="Drag to size the map" onpointerdown={(e) => start("pinned", e)}></div>
    {@render children(() => {})}
  </div>
{/if}

<style>
  .dock {
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line-strong);
  }
  .over {
    position: absolute;
    z-index: 5;
    border-radius: var(--radius);
    overflow: hidden;
    box-shadow: 0 10px 40px var(--scrim);
  }
  .pinned {
    position: relative;
    flex: 0 0 auto;
    border-width: 0 0 0 1px;
  }
  .grip {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 14px;
    height: 14px;
    cursor: nwse-resize;
    z-index: 3;
    background: linear-gradient(135deg, transparent 50%, var(--line-strong) 50%);
  }
  .edge {
    position: absolute;
    left: -3px;
    top: 0;
    bottom: 0;
    width: 6px;
    cursor: ew-resize;
    z-index: 3;
  }
</style>
