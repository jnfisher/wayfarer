// Screenshot the page against canned data, with no gateway, brain or game server: the built
// page (`npm run build`) is served from ui/dist, and Playwright answers its WebSocket with six
// made-up characters in two parties (C-176, for docs/images). Needs Chromium once
// (`npx playwright install chromium`). Not part of CI.
//
//   node scripts/canned-shots.mjs OUT_DIR [WIDTHxHEIGHT]

import { createServer } from "node:http";
import { mkdirSync, readFileSync, existsSync } from "node:fs";
import { extname, join, normalize } from "node:path";
import { chromium } from "playwright";

const [out = "shots", size = "1440x900"] = process.argv.slice(2);
const [width, height] = size.split("x").map(Number);
mkdirSync(out, { recursive: true });

const DIST = new URL("../dist/", import.meta.url).pathname;
if (!existsSync(join(DIST, "index.html"))) {
  console.error("no ui/dist: run `npm run build` first");
  process.exit(2);
}
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff": "font/woff", ".woff2": "font/woff2", ".ttf": "font/ttf", ".svg": "image/svg+xml" };
const server = createServer((req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname)).replace(/^\/+/, "");
  const file = join(DIST, path || "index.html");
  if (!file.startsWith(DIST) || !existsSync(file)) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
  res.end(readFileSync(file));
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const url = `http://127.0.0.1:${server.address().port}/`;

// ---- The canned world -------------------------------------------------------------------------

const now = Date.now();
const ago = (min) => new Date(now - min * 60000).toISOString();
const SERVER = "127.0.0.1:2323";

/** [id, name, class, level, hp, hpMax, mana, manaMax, exp, pct, exp/h, narration, doing] */
const CAST = [
  ["aria", "Aria", "Cleric", 22, 141, 160, 88, 120, 912340, 61, 48200, "Loop Fire Caves: to stop 4/9 Magma Chamber", "healing Bram"],
  ["bram", "Bram", "Warrior", 23, 212, 260, 0, 0, 1043200, 34, 51900, "Fight: magma worm", "attacking magma worm"],
  ["cole", "Cole", "Mage", 21, 96, 118, 141, 190, 801950, 78, 46700, "Fight: magma worm", "casting fireball"],
  ["dara", "Dara", "Ranger", 18, 133, 150, 40, 60, 402300, 12, 30100, "Loop Old Mill: to stop 2/5 Granary", ""],
  ["eli", "Eli", "Thief", 17, 61, 110, 0, 0, 350800, 55, 27800, "Recover: resting to 85% in Old Mill, Loft", "resting with the party"],
  ["fen", "Fen", "Druid", 12, 70, 88, 52, 70, 98000, 40, 0, "Waiting here", ""],
];

const SESSIONS = CAST.map(([id, name]) => ({ id, name, server: SERVER, state: "realm", last_seq: 1 }));
const PARTIES = [
  {
    party: { id: "p1", leader: "aria", followers: ["bram", "cole"] },
    members: [
      { session: "bram", state: "joined", rank: "front" },
      { session: "cole", state: "joined", rank: "back" },
    ],
  },
  {
    party: { id: "p2", leader: "dara", followers: ["eli"] },
    members: [{ session: "eli", state: "resting", detail: "62%", rank: "mid" }],
  },
];

function character([id, name, cls, level, hp, hpMax, mana, manaMax, exp, pct, rate, narration, doing]) {
  const fire = ["aria", "bram", "cole"].includes(id);
  return {
    name,
    class: cls,
    level,
    hp,
    hp_max: hpMax,
    ...(manaMax ? { mana, mana_max: manaMax } : { prompt_form: "hp" }),
    exp,
    exp_percent: pct,
    room_title: fire ? "Fire Caves, Magma Chamber" : id === "fen" ? "Newhaven, Town Square" : "Old Mill, Granary",
    room_exits: fire ? ["north", "east", "down"] : ["south", "west"],
    in_combat: id === "bram" || id === "cole",
    position: { map: 1, room: fire ? 2412 : 1830, candidates: 1 },
    here: fire
      ? {
          monsters: [
            { name: "magma worm", count: 2, hostile: true, fought: true },
            { name: "fire giant", count: 1, hostile: true, boss: true },
          ],
          players: [
            { name: "Aria", ours: true },
            { name: "Bram", ours: true },
            { name: "Cole", ours: true },
          ],
          coins: [{ kind: "gold", count: 37 }],
        }
      : { players: id === "fen" ? [] : [{ name: "Dara", ours: true }, { name: "Eli", ours: true }] },
    rule_set: { rules: "1.20", probes: 1, help: [] },
    bot: {
      state: id === "fen" ? "stopped" : "running",
      mode: id === "eli" ? "recover" : "fight",
      narration: id === "fen" ? "" : narration,
      ...(doing ? { doing } : {}),
      flee_on: id !== "fen",
      ...(id === "aria" || id === "dara"
        ? {
            task: {
              loop_id: id === "aria" ? "1:2400:9:doors:0" : "1:1800:5:doors:0",
              loop_name: id === "aria" ? "Fire Caves" : "Old Mill",
              stop: id === "aria" ? 3 : 1,
              stops: Array(id === "aria" ? 9 : 5).fill({ map: 1, room: 1 }),
              skip: [],
            },
          }
        : {}),
    },
    ...(rate ? { run: { run_started_at: ago(95), exp_per_hour: rate, kills: 40 + level, deaths: 0, flees: 1, rests: 6, exp_gained: Math.round((rate * 95) / 60) } } : {}),
  };
}

const blow = { crits: 0, dodged: 0, glances: 0, resisted: 0, mana: 0, per_mana_hundredths: 0, casts: 0, lines: 0, elements: [], area_seen: 0 };
function combat(id) {
  const caster = id === "cole" || id === "aria";
  return {
    since: ago(95),
    swings: 420,
    accuracy_per_mille: 760,
    crit_rate_per_mille: 80,
    rows: [],
    misses: 100,
    dodged: 12,
    glances: 8,
    backstab_tries: 0,
    backstab_crits: 0,
    cast_misses: 3,
    cast_accuracy_per_mille: 950,
    round: { kind: "round", count: 300, per_mille: 0, min: 0, max: 260, avg_tenths: caster ? 980 : 760 },
    kills: 51,
    flees: 1,
    weaves_resisted: 0,
    spell_kills: caster ? 20 : 0,
    intercepts: 0,
    no_weave: [],
    attacks: caster
      ? [
          { ...blow, kind: "cast", name: "fireball", tries: 160, hits: 152, resisted: 8, min: 30, max: 92, avg_tenths: 610, mana: 1600, casts: 160, lines: 160, per_mana_hundredths: 580, elements: [{ element: "fire", damage: 9272 }] },
          { ...blow, kind: "swing", tries: 120, hits: 80, misses: 40, min: 4, max: 18, avg_tenths: 104 },
        ]
      : [
          { ...blow, kind: "swing", tries: 420, hits: 320, crits: 34, misses: 100, min: 8, max: 71, avg_tenths: 312 },
          { ...blow, kind: "weapon", name: "flamberge: flame lick", tries: 60, hits: 60, min: 10, max: 22, avg_tenths: 160, elements: [{ element: "fire", damage: 960 }] },
        ],
    monsters: [],
    elements: [],
  };
}
function stats(id) {
  return {
    type: "stats",
    session: id,
    runs: [{ started_at: ago(95), minutes: 95, exp_per_hour: 48000, kills: 51, deaths: 0, flees: 1, rests: 6, exp_gained: 76000 }],
    samples: Array.from({ length: 30 }, (_, i) => ({ at: ago(30 - i), exp: 900000 + i * 800 })),
    combat: combat(id),
  };
}

// Some coloured game text for the terminals: a room, a fight and a prompt.
const E = "\x1b[";
function terminal(id) {
  const [, name, , , hp, , mana, manaMax] = CAST.find((c) => c[0] === id);
  const prompt = manaMax ? `[HP=${hp}/MA=${mana}]:` : `[HP=${hp}]:`;
  const lines = [
    `${E}1;36mFire Caves, Magma Chamber${E}0m`,
    `${E}0;37m    The air shimmers with heat. Rivers of molten rock crawl along the cavern floor,`,
    `casting a red glow across the jagged walls. A narrow ledge winds around the chamber.${E}0m`,
    `${E}1;33mYou notice 37 gold crowns here.${E}0m`,
    `${E}1;35mAlso here: ${E}0;35mAria, Bram, Cole, magma worm, magma worm, fire giant.${E}0m`,
    `${E}0;32mObvious exits: north, east, down${E}0m`,
    `${prompt}`,
    `${E}1;31m*Combat Engaged*${E}0m`,
    `${E}1;31mThe magma worm lashes at ${name} for 14 damage!${E}0m`,
    `${E}0;36mCole casts fireball on magma worm for 64 damage!${E}0m`,
    `${E}1;37mBram slices magma worm for 41 damage!${E}0m`,
    `${E}0;33mAria casts cure light wounds on Bram, healing 22 damage.${E}0m`,
    `${E}1;31mThe magma worm bites Bram for 9 damage!${E}0m`,
    `${E}1;37mBram slices magma worm for 37 damage!${E}0m`,
    `${E}0;36mCole casts fireball on magma worm for 71 damage!${E}0m`,
    `${E}1;37mThe magma worm collapses with a hiss.${E}0m`,
    `${E}0;32mYou gain 1,840 experience.${E}0m`,
    `${prompt}`,
  ];
  return lines.join("\r\n") + " ";
}

// ---- The page -------------------------------------------------------------------------------

function canned(ws) {
  const send = (m) => ws.send(JSON.stringify(m));
  ws.onMessage((raw) => {
    const m = JSON.parse(String(raw));
    if (process.env.CANNED_DEBUG) console.error(`page sent ${m.type} ${m.session ?? ""}`);
    switch (m.type) {
      case "hello":
        send({ type: "welcome", protocol: m.protocol, server_build: "canned", sessions: SESSIONS });
        send({ type: "brain_state", attached: true });
        send({ type: "brain_info", build: "canned", started_at: ago(120) });
        for (const c of CAST) send({ type: "character", session: c[0], state: character(c) });
        send({ type: "parties", parties: PARTIES });
        break;
      case "history_request":
        // A pane that opens asks for what it missed: the canned screen is the session's only chunk.
        send({
          type: "history",
          session: m.session,
          chunks: (m.after_seq ?? 0) < 1 ? [{ seq: 1, text: terminal(m.session) }] : [],
        });
        break;
      case "parties_request":
        send({ type: "parties", parties: PARTIES });
        break;
      case "stats_request":
        send(stats(m.session));
        break;
      default:
        break;
    }
  });
}

// CHROMIUM_PATH picks a browser when Playwright's own download is missing. The terminals
// draw with WebGL, which a headless browser without a GPU only gives through SwiftShader.
const browser = await chromium.launch({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
  ...(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {}),
});
try {
  const shot = async (name, theme, act) => {
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2 });
    if (theme) await context.addInitScript((t) => localStorage.setItem("wayfarer.theme", t), theme);
    const page = await context.newPage();
    page.on("pageerror", (e) => console.error(`page: ${e.message}`));
    await page.routeWebSocket(/\/ws$/, canned);
    await page.goto(url);
    await page.waitForSelector("header.top");
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(800);
    if (act) await act(page);
    await page.waitForTimeout(800);
    await page.screenshot({ path: join(out, name) });
    console.log(`wrote ${join(out, name)}`);
    await context.close();
  };
  await shot("web-ui-command.png");
  // No Play shot: its terminals draw with WebGL, which comes out blank in a headless browser
  // here even with SwiftShader. Take that one by hand against a live gateway.
  await shot("web-ui-classic.png", "classic");
} finally {
  await browser.close();
  server.close();
}
