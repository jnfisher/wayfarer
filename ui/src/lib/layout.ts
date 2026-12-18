// The terminal's shape and font fitting (docs/plan/05-ui.md, "Fonts and scaling").

/** The terminal's shape in character cells: 80 columns, and the 24 rows the game draws for. */
export const TERM_COLS = 80;
export const TERM_ROWS = 24;
/** Width over height of one cell of the VGA 8x16 font. */
export const CELL_ASPECT = 8 / 16;

/**
 * The largest whole font size whose `cols` columns fit in `width` pixels, for a font whose
 * cell is `cellAspect` times its size wide. At least `min`.
 */
export function fitFontSize(width: number, cellAspect = CELL_ASPECT, cols = TERM_COLS, min = 6) {
  return Math.max(min, Math.floor(width / (cols * cellAspect)));
}

/** The rows a pane shown alone shows at least (John, 2026-11-25: 80 columns across a whole
 * screen leaves a huge font and the game's 24 rows; more text matters more). */
export const ZOOMED_ROWS = 40;

/**
 * The font size for a pane shown alone: the largest whose 80 columns fit the `width`, but no
 * larger than lets `rows` rows fit the `height`. At least `min`.
 */
export function fitZoomedFontSize(width: number, height: number, rows = ZOOMED_ROWS, min = 6) {
  return Math.max(min, Math.min(fitFontSize(width, CELL_ASPECT, TERM_COLS, min), Math.floor(height / rows)));
}

/** The part of `localStorage` the map's places and the go box's recent rooms are kept in. */
export interface LayoutStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}
