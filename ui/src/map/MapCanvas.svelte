<script lang="ts">
  // The new map's canvas (C-171): one sheet drawn from lib/sheet.ts's plan, zoomed with the
  // wheel or a pinch about the pointer and panned by dragging. A click on a room or a marked
  // exit is handed to the panel, which opens its card; a double click on a room is Go here.
  import { onThemeChange } from "../lib/theme";
  import {
    markAtPoint,
    panBy,
    plan as planView,
    roomAtPoint,
    wheelFactor,
    zoomBy,
    type DrawPlan,
    type ExitMark,
    type SheetIndex,
    type SheetMarks,
    type SheetView,
  } from "../lib/sheet";
  import { blend, drawPicture, drawSheet, PLAIN_COLOURS, pictureSize, type Picture, type SheetColours, type SheetLoop } from "../lib/sheet-draw";

  interface Props {
    sheet: SheetIndex;
    view: SheetView;
    marks: SheetMarks;
    loop?: SheetLoop | null;
    barred: Set<string>;
    /** The room and the mark whose card is open. */
    selected?: number;
    selectedMark?: ExitMark | null;
    width?: number;
    height?: number;
    /** What the last frame took and drew, for the panel's footer. */
    drawMs?: number;
    drawn?: number;
    label: string;
    onroom: (room: number, x: number, y: number) => void;
    onmark: (mark: ExitMark, x: number, y: number) => void;
    ondouble: (room: number) => void;
    onempty: () => void;
    /** The player moved the view by hand (a drag, the wheel or a pinch). */
    onmanual: () => void;
    /** What is under the pointer, for the panel's tip: a room (-1 none) or a mark. */
    onhover?: (room: number, mark: ExitMark | null, x: number, y: number) => void;
  }

  let {
    sheet,
    view = $bindable(),
    marks,
    loop = null,
    barred,
    selected = -1,
    selectedMark = null,
    width = $bindable(0),
    height = $bindable(0),
    drawMs = $bindable(0),
    drawn = $bindable(0),
    label,
    onroom,
    onmark,
    ondouble,
    onempty,
    onmanual,
    onhover,
  }: Props = $props();

  let canvas = $state<HTMLCanvasElement>();
  let hover = $state(-1);

  const currentPlan = $derived<DrawPlan>(planView(sheet, view, width, height, barred));

  // The theme's colours, read again when it changes.
  let themeTick = $state(0);
  $effect(() => onThemeChange(() => themeTick++));
  const colours = $derived.by((): SheetColours => {
    void themeTick;
    if (typeof document === "undefined") return PLAIN_COLOURS;
    const st = getComputedStyle(document.documentElement);
    const t = (name: string, fallback: string) => st.getPropertyValue(name).trim() || fallback;
    const room = t("--map-room", PLAIN_COLOURS.room);
    const exit = t("--map-exit", PLAIN_COLOURS.exit);
    return {
      background: t("--map-background", PLAIN_COLOURS.background),
      room,
      edge: t("--line-strong", PLAIN_COLOURS.edge),
      spawn: t("--map-spawn", PLAIN_COLOURS.spawn),
      visited: blend(room, exit, 0.28),
      exit,
      exitDim: t("--map-exit-dim", PLAIN_COLOURS.exitDim),
      door: t("--text", PLAIN_COLOURS.door),
      locked: t("--emphasis", PLAIN_COLOURS.locked),
      barred: t("--state-danger", PLAIN_COLOURS.barred),
      gate: t("--state-mana", PLAIN_COLOURS.gate),
      here: t("--accent", PLAIN_COLOURS.here),
      candidate: t("--emphasis", PLAIN_COLOURS.candidate),
      route: t("--map-route", PLAIN_COLOURS.route),
      loop: t("--map-loop", PLAIN_COLOURS.loop),
      mark: t("--info", PLAIN_COLOURS.mark),
      shop: t("--info", PLAIN_COLOURS.shop),
      lair: t("--state-danger", PLAIN_COLOURS.lair),
      label: t("--text", PLAIN_COLOURS.label),
      hover: t("--text-strong", PLAIN_COLOURS.hover),
      font: t("--font-ui", PLAIN_COLOURS.font),
    };
  });

  // Far out a level is drawn once to a picture and scaled; kept per sheet, level and theme.
  let pictures = new Map<number, Picture>();
  let picturesFor: { colours: SheetColours; sheet: SheetIndex } | null = null;
  function pictureOf(level: number): Picture | null {
    if (picturesFor?.colours !== colours || picturesFor.sheet !== sheet) {
      pictures = new Map();
      picturesFor = { colours, sheet };
    }
    const key = level;
    const had = pictures.get(key);
    if (had) return had;
    const size = pictureSize(sheet);
    const img = document.createElement("canvas");
    img.width = size.width;
    img.height = size.height;
    const ctx = img.getContext("2d");
    if (!ctx) return null;
    drawPicture(ctx, sheet, level, colours);
    const pic = { image: img, scale: size.scale, ox: size.ox, oy: size.oy };
    // A few levels kept, for stepping up and down far out.
    if (pictures.size >= 8) pictures.delete(pictures.keys().next().value!);
    pictures.set(key, pic);
    return pic;
  }

  // The screen's pixel ratio: a window moved to another screen, or the page zoomed, draws again.
  let dpr = $state(typeof window === "undefined" ? 1 : window.devicePixelRatio || 1);
  $effect(() => {
    if (typeof window.matchMedia !== "function") return;
    let mq: MediaQueryList | null = null;
    const changed = () => {
      dpr = window.devicePixelRatio || 1;
      watch();
    };
    const watch = () => {
      mq?.removeEventListener("change", changed);
      mq = window.matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`);
      mq.addEventListener("change", changed);
    };
    watch();
    return () => mq?.removeEventListener("change", changed);
  });

  // One draw a frame, however many changes came in it.
  let frame = 0;
  $effect(() => {
    const input = {
      sheet,
      view,
      width,
      height,
      plan: currentPlan,
      marks,
      loop,
      hover,
      selected,
      selectedMark,
      colours,
      dpr,
    };
    if (!canvas || width === 0 || height === 0) return;
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => draw(input));
    return () => cancelAnimationFrame(frame);
  });

  function draw(d: {
    sheet: SheetIndex;
    view: SheetView;
    width: number;
    height: number;
    plan: DrawPlan;
    marks: SheetMarks;
    loop: SheetLoop | null;
    hover: number;
    selected: number;
    selectedMark: ExitMark | null;
    colours: SheetColours;
    dpr: number;
  }) {
    if (!canvas) return;
    const t0 = performance.now();
    const dpr = d.dpr;
    const w = Math.round(d.width * dpr);
    const h = Math.round(d.height * dpr);
    if (canvas.width !== w) canvas.width = w;
    if (canvas.height !== h) canvas.height = h;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const picture = d.plan.detail === "picture" ? pictureOf(d.view.level) : null;
    drawn = drawSheet(ctx, { ...d, picture }, d.colours);
    drawMs = performance.now() - t0;
  }

  // Pointers: one that presses and does not move is a click; one that moves pans; two pinch.
  const pointers = new Map<number, { x: number; y: number }>();
  let press: { x: number; y: number; dragged: boolean } | null = null;
  let pinch: { dist: number; mx: number; my: number } | null = null;

  function local(e: { clientX: number; clientY: number }): [number, number] {
    const r = canvas!.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }

  function pinchState() {
    const [a, b] = [...pointers.values()];
    return { dist: Math.hypot(a.x - b.x, a.y - b.y) || 1, mx: (a.x + b.x) / 2, my: (a.y + b.y) / 2 };
  }

  function onpointerdown(e: PointerEvent) {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    canvas?.setPointerCapture?.(e.pointerId);
    const [x, y] = local(e);
    pointers.set(e.pointerId, { x, y });
    if (pointers.size === 2) {
      pinch = pinchState();
      press = null;
    } else if (pointers.size === 1) {
      press = { x, y, dragged: false };
    }
  }

  function onpointermove(e: PointerEvent) {
    const [x, y] = local(e);
    const p = pointers.get(e.pointerId);
    if (p && pinch && pointers.size === 2) {
      p.x = x;
      p.y = y;
      const now = pinchState();
      let v = panBy(view, now.mx - pinch.mx, now.my - pinch.my);
      v = zoomBy(v, now.dist / pinch.dist, now.mx, now.my);
      view = v;
      pinch = now;
      onmanual();
      return;
    }
    if (p && press) {
      const [dx, dy] = [x - p.x, y - p.y];
      if (press.dragged || Math.hypot(x - press.x, y - press.y) > 4) {
        if (!press.dragged) onmanual();
        press.dragged = true;
        view = panBy(view, dx, dy);
        p.x = x;
        p.y = y;
        hover = -1;
        onhover?.(-1, null, x, y);
      }
      return;
    }
    const m = markAtPoint(currentPlan, view, x, y);
    hover = m ? -1 : roomAtPoint(sheet, view, x, y);
    onhover?.(hover, m, x, y);
  }

  function onpointerup(e: PointerEvent) {
    const was = press;
    pointers.delete(e.pointerId);
    if (pointers.size < 2) pinch = null;
    if (pointers.size > 0) return;
    press = null;
    if (!was || was.dragged) return;
    const [x, y] = local(e);
    const m = markAtPoint(currentPlan, view, x, y);
    if (m) {
      onmark(m, x, y);
      return;
    }
    const i = roomAtPoint(sheet, view, x, y);
    if (i >= 0) onroom(i, x, y);
    else onempty();
  }

  function onpointercancel(e: PointerEvent) {
    pointers.delete(e.pointerId);
    pinch = null;
    press = null;
  }

  function onpointerleave() {
    if (pointers.size > 0) return;
    hover = -1;
    onhover?.(-1, null, 0, 0);
  }

  function ondblclick(e: MouseEvent) {
    const [x, y] = local(e);
    const i = roomAtPoint(sheet, view, x, y);
    if (i >= 0) ondouble(i);
  }

  function onwheel(e: WheelEvent) {
    e.preventDefault();
    if (e.deltaY === 0) return;
    const [x, y] = local(e);
    view = zoomBy(view, wheelFactor(e.deltaY, e.deltaMode), x, y);
    onmanual();
  }

  // Svelte adds wheel handlers as passive, which can't stop the page scrolling.
  $effect(() => {
    const c = canvas;
    if (!c) return;
    c.addEventListener("wheel", onwheel, { passive: false });
    return () => c.removeEventListener("wheel", onwheel);
  });
</script>

<div class="canvas" bind:clientWidth={width} bind:clientHeight={height}>
  <canvas
    bind:this={canvas}
    style:width="{width}px"
    style:height="{height}px"
    class:pointing={hover >= 0}
    aria-label={label}
    {onpointerdown}
    {onpointermove}
    {onpointerup}
    {onpointercancel}
    {onpointerleave}
    {ondblclick}
  ></canvas>
</div>

<style>
  .canvas {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    cursor: grab;
    touch-action: none;
  }
  canvas.pointing {
    cursor: pointer;
  }
</style>
