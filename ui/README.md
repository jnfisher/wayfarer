# wayfarer web UI

Svelte 5, TypeScript and Vite; each session is an [xterm.js](https://xtermjs.org/) terminal
(WebGL renderer, xterm's DOM renderer as the fallback). How to use it:
[`docs/web-ui.md`](../docs/web-ui.md).

```sh
npm ci
npm run dev        # http://localhost:5173, /ws proxied to a gateway on 127.0.0.1:7373
npm run build      # dist/, served by `wayfarer gateway` (default --ui-dir ./ui/dist)
npm run check      # svelte-check (types, Svelte warnings fail it)
npm test           # vitest
```

| Path | What |
|---|---|
| `src/proto/` | The wire types, generated from `wayfarer-proto` (`cargo test -p wayfarer-proto -- --ignored regenerate`); never edit by hand |
| `src/lib/gateway.ts` | The protocol client, no Svelte: hello, dispatch, backfill, catching up after a gap or a reconnect, backoff, the token |
| `src/App.svelte`, `src/shell/` | The page: the top bar, the view under it, the character list and the panel over the view (`src/lib/shell.ts`), the keys (`src/lib/keys.ts`) |
| `src/command/`, `src/play/`, `src/damage/`, `src/combat/` | The four views: Command's cards and party log, Play's panes (terminal or Reader, the pane's controls, the input line), Damage and Combat |
| `src/map/`, `src/lib/sheet.ts`, `src/lib/sheet-draw.ts` | The map panel (`Alt+M`): a `map_sheet` indexed once and drawn on a 2D canvas; the room's and the exit's cards; the go box, loops list and walk bar |
| `src/settings/`, `src/lib/settings.ts` | The settings (`Alt+T`): the rows, the number checked, the change sent |
| `src/*Panel.svelte`, `src/GearPlanner.svelte`, `src/Help.svelte` | The panels over the view: Parties, Blessings, Accounts, Dev, the gear planner and Help |
| `src/Terminal.svelte`, `src/lib/terminals.ts`, `src/lib/layout.ts` | A session's xterm, kept alive across views, and its font sizing |
| `src/lib/state.ts`, `src/lib/header.ts` | What the brain has said (snapshots, merge patches, `brain_state`, and the dev panel's bounded event, unclassified-line and notice buffers) |
| `src/lib/input.ts`, `src/lib/sinks.ts` | Command history per character; terminal text waiting for its terminal |
| `src/lib/theme.ts`, `src/themes/`, `src/app.css` | Themes (`docs/web-ui.md` "Themes"): the token list, one CSS file per theme, the choice kept and switched, the terminal's colours read back from the tokens |
| `public/fonts/` | The VGA web font and the themes' fonts, with their licences |
| `scripts/fake-bbs.mjs` | A stand-in game server replaying `tests/fixtures/captures/*/raw.bin` |
| `scripts/screenshot.mjs` | A Playwright screenshot of a running gateway's page (`npx playwright install chromium` once) |
| `scripts/canned-shots.mjs` | Screenshots of the built page against canned data, no gateway (the `docs/images/web-ui-*.png`); `CHROMIUM_PATH` picks a browser |

**Output, once each and in order.** The client keeps each session's last written `seq`. A new
terminal asks for the latest 2,000 chunks (`before_seq` = the session's `last_seq` + 1, from
`welcome`) and holds live output until they arrive. A live chunk past the next `seq`, or a
`lagged`, fetches the gap (`after_seq`); after a reconnect it asks for everything after the
last `seq`, a page of 2,000 at a time. Chunks it already has are dropped.

**Looking at it without a game server:**

```sh
node ui/scripts/fake-bbs.mjs 4001=tests/fixtures/captures/fight-arena/raw.bin:6898
# a wayfarer.toml whose server is 127.0.0.1:4001, then:
cargo run -- gateway --config /path/to/wayfarer.toml --ui-dir ui/dist
npm --prefix ui run screenshot -- http://127.0.0.1:7373/ page.png 1280x800
```
