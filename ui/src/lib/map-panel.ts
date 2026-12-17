// Where the new map panel sits (C-171): popped over the view or pinned on its right, and its
// size, kept per browser. No Svelte here.

import type { LayoutStorage } from "./layout";

export type MapMode = "over" | "pinned";

export interface MapPlace {
  mode: MapMode;
  /** The popped-over panel's box, in pixels from the view's top left corner. */
  over: { x: number; y: number; w: number; h: number };
  /** The pinned panel's width. */
  pinnedW: number;
}

export const MAP_PLACE_KEY = "wayfarer.mapPanel";
export const MIN_W = 320;
export const MIN_H = 300;

export const DEFAULT_PLACE: MapPlace = { mode: "over", over: { x: 16, y: 16, w: 560, h: 520 }, pinnedW: 440 };

const num = (v: unknown, fallback: number, min: number) =>
  typeof v === "number" && Number.isFinite(v) ? Math.max(min, Math.round(v)) : fallback;

/** The kept place, or the default for anything missing or broken. */
export function loadMapPlace(storage: LayoutStorage | undefined): MapPlace {
  try {
    const raw = storage?.getItem(MAP_PLACE_KEY);
    if (!raw) return structuredClone(DEFAULT_PLACE);
    const p = JSON.parse(raw) as Partial<MapPlace>;
    const d = DEFAULT_PLACE;
    return {
      mode: p.mode === "pinned" ? "pinned" : "over",
      over: {
        x: num(p.over?.x, d.over.x, 0),
        y: num(p.over?.y, d.over.y, 0),
        w: num(p.over?.w, d.over.w, MIN_W),
        h: num(p.over?.h, d.over.h, MIN_H),
      },
      pinnedW: num(p.pinnedW, d.pinnedW, MIN_W),
    };
  } catch {
    return structuredClone(DEFAULT_PLACE);
  }
}

export function saveMapPlace(storage: LayoutStorage | undefined, place: MapPlace): void {
  try {
    storage?.setItem(MAP_PLACE_KEY, JSON.stringify(place));
  } catch {
    // quota, private mode, blocked site data
  }
}

/** The popped-over box kept inside a view of `w` by `h`: moved in, then shrunk if it must be. */
export function fitOver(over: MapPlace["over"], w: number, h: number): MapPlace["over"] {
  if (w <= 0 || h <= 0) return over;
  const bw = Math.max(Math.min(over.w, w), Math.min(MIN_W, w));
  const bh = Math.max(Math.min(over.h, h), Math.min(MIN_H, h));
  return { x: Math.max(0, Math.min(over.x, w - bw)), y: Math.max(0, Math.min(over.y, h - bh)), w: bw, h: bh };
}

/** The pinned width kept to between the least and most of a view `w` wide (two thirds). */
export function fitPinned(width: number, w: number): number {
  if (w <= 0) return width;
  return Math.round(Math.max(Math.min(MIN_W, w), Math.min(width, (w * 2) / 3)));
}
