// The demo library for the screenshots (scripts/screenshots.mjs): made-up games, runners and
// settings (their artwork is in screenshots-art.mjs), and a stand-in for Tauri's IPC that answers the frontend's
// commands from this data. Nothing here reads the real library or config.

const HOME = "/home/player";
const DATA = `${HOME}/.local/share/com.tristan.laufzeit`;
const ART = `${DATA}/artwork`;

// Seconds since the Unix epoch, for a fixed day in 2026.
const day = (date) => Math.floor(Date.parse(`${date}T12:00:00Z`) / 1000);

const overrides = () => ({ performance: {}, graphics: {}, overlay: {}, proton: {}, fsr4_model: null });

// id, name, runner, store (if installed from one)
const GAMES = [
  ["starfall", "Starfall Odyssey", "GE-Proton10-4"],
  ["ironvale", "Ironvale Chronicles", "GE-Proton10-4"],
  ["neon-drift", "Neon Drift 2088", "GE-Proton9-27"],
  ["lantern", "The Lantern Keeper", "wine-10.12-staging-amd64"],
  ["hollow-tide", "Hollow Tide", "GE-Proton10-4"],
  ["pixel-garden", "Pixel Garden", "wine-10.12-staging-amd64"],
  ["frostbound", "Frostbound Tactics", "GE-Proton9-27"],
  ["moonlit", "Moonlit Caravan", "GE-Proton10-4", ["epic", "Cardamom"]],
  ["verdant", "Echoes of Verdant", "wine-10.12-staging-amd64", ["gog", "1427"]],
  ["rustwood", "Rustwood Rally", "GE-Proton10-1"],
];

// Store games not installed yet; the first two are downloading.
const STORE_ONLY = [
  ["epic", "Juniper", "Skyforge Arena"],
  ["gog", "2093", "Quiet Harbor"],
  ["amazon", "amzn1.adg.product.demo", "Cinder Protocol"],
];

// The names of all games, by the file name of their artwork.
export const COVERS = Object.fromEntries([...GAMES.map(([id, name]) => [id, name]), ...STORE_ONLY.map(([store, app, name]) => [`${store}-${app}`, name])]);

const games = GAMES.map(([id, name, runner, store]) => {
  const folder = name.replace(/[^A-Za-z0-9]+/g, "");
  return {
    id,
    name,
    exe_path: `${HOME}/Games/${folder}/${folder}.exe`,
    prefix_path: `${HOME}/Games/Prefixes/${id}`,
    runner_id: runner,
    runner_choice: "unknown",
    env_vars: {},
    launch_args: "",
    notes: "",
    icon: null,
    cover_path: `/demo/artwork/${id}.svg`,
    steamgriddb_id: null,
    cover_grid_id: null,
    cover_url: `https://cdn2.steamgriddb.com/grid/${id}.svg`,
    steamgriddb_icon_grid_id: null,
    steamgriddb_icon_url: null,
    artwork: {},
    umu_id: null,
    umu_store: null,
    overrides: overrides(),
    store: store
      ? {
          store: store[0],
          app_name: store[1],
          install_path: `${HOME}/Games/${folder}`,
          prerequisites: [],
          cloud_saves: false,
        }
      : null,
  };
});

const key = (id) => {
  const game = games.find((g) => g.id === id);
  return game.store ? `${game.store.store}:${game.store.app_name}` : id;
};

const storeGames = [
  ...games
    .filter((g) => g.store)
    .map((g) => ({
      store: g.store.store,
      app_name: g.store.app_name,
      update_available: false,
      title: g.name,
      cover_path: `${ART}/${g.id}.svg`,
      game_id: g.id,
    })),
  ...STORE_ONLY.map(([store, app, title]) => ({
    store,
    update_available: false,
    app_name: app,
    title,
    cover_path: `${ART}/${store}-${app}.svg`,
    game_id: null,
  })),
];

const activity = (added, played, hours) => ({
  added_at: day(added),
  last_played: played ? day(played) : null,
  playtime_secs: Math.round(hours * 3600),
  days: {},
});

const library = {
  categories: [
    {
      id: "coop",
      name: "Co-op nights",
      games: [key("hollow-tide"), key("rustwood"), "epic:Juniper"],
    },
    { id: "cozy", name: "Cozy", games: [key("lantern"), key("pixel-garden"), key("verdant")] },
  ],
  favorites: [key("starfall"), key("hollow-tide"), key("lantern")],
  hidden: [],
  activity: {
    [key("starfall")]: activity("2026-03-02", "2026-06-14", 41.5),
    [key("ironvale")]: activity("2026-02-11", "2026-05-30", 18.2),
    [key("neon-drift")]: activity("2026-04-20", "2026-06-12", 9.75),
    [key("lantern")]: activity("2026-01-08", "2026-06-13", 26),
    [key("hollow-tide")]: activity("2026-05-01", "2026-06-10", 12.3),
    [key("pixel-garden")]: activity("2026-05-18", null, 0),
    [key("frostbound")]: activity("2026-03-27", "2026-04-02", 3.4),
    [key("moonlit")]: activity("2026-06-01", "2026-06-11", 5.1),
    [key("verdant")]: activity("2026-02-28", "2026-05-21", 14),
    [key("rustwood")]: activity("2026-06-05", null, 0),
  },
  tested: {
    [key("starfall")]: {
      status: "works",
      note: "Runs at a steady 60 FPS with FSR on. Controller works out of the box.",
      tested_at: day("2026-06-14"),
      runner_id: "GE-Proton10-4",
      exe_path: games[0].exe_path,
    },
    [key("lantern")]: {
      status: "works",
      note: "",
      tested_at: day("2026-05-20"),
      runner_id: "wine-10.12-staging-amd64",
      exe_path: games[3].exe_path,
    },
    [key("frostbound")]: {
      status: "issues",
      note: "Intro video stays black; skip it with Escape.",
      tested_at: day("2026-04-02"),
      runner_id: "GE-Proton9-27",
      exe_path: games[6].exe_path,
    },
  },
  steam_apps: {},
};

const compat = (tier, umu, steam = null) => ({
  umu_id: umu,
  umu_store: umu ? "none" : null,
  protondb_tier: tier,
  steam_app_id: steam,
});

const compatibility = {
  [key("starfall")]: compat("platinum", "umu-starfall"),
  [key("ironvale")]: compat("gold", null),
  [key("neon-drift")]: compat("platinum", null),
  [key("lantern")]: compat("silver", null),
  [key("hollow-tide")]: compat("gold", "umu-hollowtide"),
  [key("frostbound")]: compat("bronze", null),
  [key("moonlit")]: compat("platinum", "umu-moonlit"),
  [key("rustwood")]: compat("gold", null),
  "epic:Juniper": compat("gold", null),
  "gog:2093": compat("platinum", null),
};

// What a store would say about the first game, for its page.
const about = (kind, text) => ({ kind, text, media: null });
const pictures = [1, 2, 3, 4, 5].map((n) => `/demo/artwork/scene-starfall-${n}.svg`);
// The others only appear in Big Picture and with their picture.
const brief = (id, genres, summary) => ({
  source: "Steam",
  page_url: "https://store.steampowered.com/app/480",
  summary,
  about: [],
  developers: [],
  publishers: [],
  genres,
  release_date: null,
  metacritic: null,
  metacritic_url: null,
  reviews: null,
  tags: [],
  features: null,
  heroes: [`/demo/artwork/scene-${id}-0.svg`],
  trailers: [],
  screenshots: [1, 2, 3].map((n) => ({ thumb: `/demo/artwork/scene-${id}-${n}.svg`, full: `/demo/artwork/scene-${id}-${n}.svg` })),
});
const gameInfo = {
  "Ironvale Chronicles": brief(
    "ironvale",
    ["RPG", "Strategy"],
    "Hold the last castle of the vale. Every winter the walls get higher, and so do the numbers at the gate.",
  ),
  "Neon Drift 2088": brief(
    "neon-drift",
    ["Racing", "Arcade"],
    "Race through a city that never switches its lights off. One more lap, one more rival, one more song.",
  ),
  "The Lantern Keeper": brief(
    "lantern",
    ["Adventure", "Puzzle"],
    "Carry the only light through a forest that has forgotten the day. What it doesn't reach, moves.",
  ),
  "Hollow Tide": brief(
    "hollow-tide",
    ["Exploration", "Co-op"],
    "Dive with up to three friends to the ruins below the shelf, and follow the whales that already know the way.",
  ),
  "Pixel Garden": brief("pixel-garden", ["Farming", "Casual"], "A small house, a big garden and all the time in the world."),
  "Frostbound Tactics": brief(
    "frostbound",
    ["Turn-based", "Strategy"],
    "Three heroes, one frozen board. Use the ice, the wind and the dark before the others do.",
  ),
  "Moonlit Caravan": brief(
    "moonlit",
    ["Adventure", "Trading"],
    "Lead a caravan across the dunes by night. Trade stories for water and water for a better map.",
  ),
  "Echoes of Verdant": brief(
    "verdant",
    ["Puzzle", "Exploration"],
    "The temple still answers, if you ask in the right order. A quiet puzzle adventure deep in the jungle.",
  ),
  "Rustwood Rally": brief(
    "rustwood",
    ["Racing", "Simulation"],
    "Gravel, leaves and a co-driver who has never been wrong. Fifty stages through an endless autumn.",
  ),
  "Starfall Odyssey": {
    source: "Steam",
    page_url: "https://store.steampowered.com/app/480",
    summary:
      "Cross a dying galaxy with a crew of misfits. Every star you visit is about to fall, and what you save from it decides which worlds are left at the end.",
    about: [
      about("heading", "One ship, a hundred skies"),
      about("paragraph", "Chart your own course through a hand-drawn galaxy. Trade, explore and make friends, or run from the ones you didn't make."),
      about("heading", "Features"),
      about("item", "A story that remembers whom you left behind"),
      about("item", "Real-time battles you can pause at any moment"),
      about("item", "Over 40 star systems, each with its own weather and music"),
      about("item", "Full controller support"),
      about("paragraph", "Play it in one long night or a little every evening: the galaxy waits."),
    ],
    developers: ["Paper Comet"],
    publishers: ["Paper Comet"],
    genres: ["Adventure", "RPG", "Indie"],
    release_date: "14 Nov, 2025",
    metacritic: 88,
    metacritic_url: "https://www.metacritic.com/game/starfall-odyssey/",
    reviews: { grade: "positive", verdict: "Very Positive", count: "18,240 reviews", scope: "English Reviews" },
    tags: ["Space", "Story Rich", "Adventure", "RPG", "Exploration", "Hand-drawn", "Singleplayer", "Atmospheric"],
    features: {
      controller: "full",
      modes: ["single", "coop"],
      hdr: true,
      account: null,
      drm: null,
      minimum: [
        { name: "OS", value: "Windows 10 64-bit" },
        { name: "Processor", value: "Intel Core i5-6600 or AMD Ryzen 5 1600" },
        { name: "Memory", value: "8 GB RAM" },
        { name: "Graphics", value: "GeForce GTX 1060 or Radeon RX 580" },
        { name: "Storage", value: "45 GB available space" },
      ],
      recommended: [
        { name: "OS", value: "Windows 11 64-bit" },
        { name: "Processor", value: "Intel Core i7-9700 or AMD Ryzen 5 3600" },
        { name: "Memory", value: "16 GB RAM" },
        { name: "Graphics", value: "GeForce RTX 3060 or Radeon RX 6700 XT" },
        { name: "Storage", value: "45 GB available space on an SSD" },
      ],
    },
    heroes: ["/demo/artwork/scene-starfall-0.svg"],
    trailers: [{ name: "Launch trailer", thumb: "/demo/artwork/scene-starfall-6.svg", manifest: "/demo/none.mpd" }],
    screenshots: pictures.map((url) => ({ thumb: url, full: url })),
  },
};

const NEWEST = ["GE-Proton10-4", "wine-9.22-amd64", "wine-10.12-staging-amd64"];
const runner = (id, kind) => ({
  id,
  name: id,
  path: `${DATA}/runners/${id}`,
  kind,
  family: id.replace(/-?\d[\d.-]*(?=-|$)/, ""),
  latest: NEWEST.includes(id),
});
const runners = [
  runner("GE-Proton9-27", "proton"),
  runner("GE-Proton10-1", "proton"),
  runner("GE-Proton10-4", "proton"),
  runner("wine-9.22-amd64", "wine"),
  runner("wine-10.12-staging-amd64", "wine"),
];

const release = (source, tag, date, mb) => ({
  source,
  tag,
  name: tag,
  published_at: `${date}T16:00:00Z`,
  download_url: `https://github.com/example/${source}/releases/download/${tag}/${tag}.tar.gz`,
  size: mb * 1024 * 1024,
  prerelease: false,
  withdrawn: false,
});

const releases = {
  "proton-ge": [
    release("proton-ge", "GE-Proton10-6", "2026-06-09", 512),
    release("proton-ge", "GE-Proton10-5", "2026-05-22", 509),
    release("proton-ge", "GE-Proton10-4", "2026-05-03", 507),
    release("proton-ge", "GE-Proton10-3", "2026-04-12", 498),
    release("proton-ge", "GE-Proton10-1", "2026-03-01", 495),
  ],
  "wine-kron4ek": [release("wine-kron4ek", "wine-10.12-staging-amd64", "2026-06-01", 96), release("wine-kron4ek", "wine-10.11-amd64", "2026-05-15", 92)],
  "proton-cachyos": [],
};

const PROTON_OPTIONS = [
  ["PROTON_ENABLE_HDR", "hdr", ["PROTON_USE_HDR"]],
  ["PROTON_ENABLE_WAYLAND", "wayland", []],
  ["PROTON_USE_WINED3D", "wined3d", []],
  ["PROTON_DLSS_UPGRADE", "dlss", []],
  ["PROTON_FSR4_UPGRADE", "fsr4", []],
  ["PROTON_DISABLE_NVAPI", "disablenvapi", []],
  ["PROTON_NO_NTSYNC", "nontsync", []],
  ["PROTON_NO_FSYNC", "nofsync", []],
  ["PROTON_LOCAL_SHADER_CACHE", "localshadercache", []],
].map(([env, config, aliases]) => ({ env, config, aliases }));

const account = (store, connected, name, count, tool, version) => ({
  store,
  connected,
  account_name: name,
  game_count: count,
  tool_name: tool,
  tool_version: version,
  tool_source_url: `https://github.com/Heroic-Games-Launcher/${tool}`,
  tool_needs_python: false,
});

/** A plausible share of a game's play time on some of the 30 days up to `today`, the same on every run. */
function recentDays({ added_at, playtime_secs }, today) {
  const days = {};
  if (playtime_secs === 0) return days;
  const seed = Math.round(added_at / 86400 + playtime_secs / 360);
  for (let ago = seed % 3; ago < 30; ago += 2 + ((seed + ago) % 5)) {
    const date = new Date(today.getFullYear(), today.getMonth(), today.getDate() - ago);
    const name = [date.getFullYear(), date.getMonth() + 1, date.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
    days[name] = Math.round((playtime_secs / 14) * (0.4 + ((seed * (ago + 3)) % 10) / 10));
  }
  return days;
}

/** What the commands about games, stores and runners answer. */
function libraryAnswers() {
  return {
    list_games: games,
    list_importable_games: [],
    list_save_backups: { backups: [], shared_with: [] },
    list_store_games: storeGames,
    list_store_installs: [
      { store: "epic", app_name: "Juniper", percent: 63 },
      { store: "gog", app_name: "2093", percent: 18 },
    ],
    list_partial_installs: [],
    check_store_updates: [],
    list_store_accounts: [
      account("epic", true, "player", 3, "legendary", "0.20.39"),
      account("gog", true, "player", 2, "gogdl", "1.1.2"),
      account("amazon", false, null, 0, "nile", "1.1.2"),
    ],
    list_steam_games: [games[0].id],
    list_active_games: [],
    // Flatpak-only answers; natively the app gets these.
    missing_flatpak_extensions: [],
    native_library: null,
    take_pending_launch: null,
    take_pending_install: null,
    get_library: library,
    list_runners: runners,
    list_runner_sources: [
      { id: "proton-ge", label: "Proton-GE", kind: "proton" },
      { id: "wine-kron4ek", label: "Wine (Kron4ek)", kind: "wine" },
      { id: "proton-cachyos", label: "Proton-CachyOS", kind: "proton" },
    ],
    list_prefixes: [...new Set(games.map((g) => g.prefix_path))].map((path) => ({ path })),
    prefix_states: [...new Set(games.map((g) => g.prefix_path))].map((path) => ({
      path,
      state: "ready",
    })),
  };
}

/** What the commands about the settings answer. */
function settingsAnswers() {
  return {
    list_proton_options: PROTON_OPTIONS,
    get_github_config: { token: null },
    check_for_update: null,
    get_game_sources_config: { igdb_client_id: null, igdb_client_secret: null, rawg_api_key: null },
    get_steamgriddb_config: { api_key: "demo-key" },
    get_umu_status: { installed: true, version: "1.2.9" },
    latest_umu_version: "1.2.9",
    get_directx_layers_status: [
      { id: "dxvk", label: "DXVK", installed: true, version: "v2.7.1", picked: null },
      { id: "vkd3d-proton", label: "VKD3D-Proton", installed: true, version: "v2.15", picked: null },
    ],
    list_directx_layer_versions: ["v3.2.1", "v3.2", "v3.0", "v2.7.1"],
    mako_available: false,
    get_performance_config: {
      gamemode_enabled: true,
      power_profile_enabled: true,
      inhibit_sleep_enabled: true,
    },
    check_max_map_count: {
      current: 1048576,
      recommended: 1048576,
      sufficient: true,
      can_fix: true,
    },
    check_ntsync: "ready",
    list_graphics_cards: [],
    get_graphics_config: {
      gamescope: {
        enabled: false,
        width: 1280,
        height: 720,
        output_width: 2560,
        output_height: 1440,
        filter: "fsr",
        sharpness: null,
        fps_limit: 120,
        fullscreen: true,
        hdr: false,
        adaptive_sync: false,
        grab_cursor: false,
        extra_args: "",
      },
      vkbasalt: { enabled: true, sharpen: true, sharpness: 0.4, smaa: false },
      mako: { enabled: false, multiplier: 2, mode: "balanced" },
      launch_monitor: "primary",
      gpu: null,
    },
    get_mangohud_config: {
      enabled: true,
      preset: "standard",
      position: "top-left",
      theme_color: "ffffff",
      background_alpha: 0.4,
      round_corners: true,
      show_fps: true,
      show_frametime: true,
      show_cpu: true,
      show_gpu: true,
      show_ram: false,
      show_vram: false,
      show_temps: true,
      show_gamemode: false,
      show_vkbasalt: false,
      show_hdr: false,
      show_driver: false,
      show_engine_version: false,
      show_wine: false,
      show_gpu_name: false,
      show_resolution: false,
      horizontal: false,
    },
    get_proton_config: { options: { PROTON_ENABLE_WAYLAND: true }, fsr4_model: "auto" },
    get_backup_config: { automatic: true, interval_days: 1, keep: 7, dir: null },
    list_backups: [],
    set_ui_locale: null,
  };
}

/**
 * Everything the stand-in answers with, keyed by command. Plain data, so it can be handed to the
 * page; commands that depend on their arguments are handled in `installDemo`.
 */
export function demoData(version, today = new Date()) {
  for (const activity of Object.values(library.activity)) activity.days = recentDays(activity, today);
  return {
    version,
    games,
    storeGames,
    library,
    compatibility,
    gameInfo,
    runners,
    releases,
    answers: { ...libraryAnswers(), ...settingsAnswers() },
  };
}

/**
 * Runs in the page before the app (Playwright's addInitScript): sets up what @tauri-apps/api reads
 * from `window.__TAURI_INTERNALS__`, as its own mocks module (`mockIPC`, `mockWindows`,
 * `mockConvertFileSrc`) does, and answers every command from `data`. A command without an answer
 * logs "demo: no answer for <command>" and gets an empty value, so a missing fixture shows up.
 */
export function installDemo(data) {
  localStorage.setItem("laufzeit:locale", "en");

  const callbacks = new Map();
  let nextCallback = 1;
  const listeners = new Map();

  function transformCallback(callback, once = false) {
    const id = nextCallback++;
    callbacks.set(id, (payload) => {
      if (once) callbacks.delete(id);
      return callback?.(payload);
    });
    return id;
  }

  function answer(cmd, args = {}) {
    switch (cmd) {
      case "plugin:event|listen":
        if (!listeners.has(args.event)) listeners.set(args.event, []);
        listeners.get(args.event).push(args.handler);
        return args.handler;
      case "plugin:event|unlisten": {
        const handlers = listeners.get(args.event) ?? [];
        const index = handlers.indexOf(args.eventId);
        if (index !== -1) handlers.splice(index, 1);
        return null;
      }
      case "plugin:event|emit":
        for (const handler of listeners.get(args.event) ?? []) {
          callbacks.get(handler)?.({ event: args.event, id: handler, payload: args.payload });
        }
        return null;
      case "starts_in_big_picture":
        return new URLSearchParams(location.search).has("big");
      case "set_fullscreen":
        return null;
      case "plugin:app|version":
        return data.version;
      case "get_game_icon":
        return null;
      case "get_compatibility":
        return Object.fromEntries((args.keys ?? []).filter((k) => k in data.compatibility).map((k) => [k, data.compatibility[k]]));
      case "get_game_info":
        return data.gameInfo[args.name] ?? null;
      case "list_runner_releases":
        return data.releases[args.source] ?? [];
      case "free_disk_space":
        return 412_000_000_000;
      case "get_store_install_defaults":
        return {
          install_dir: `/home/player/Games/${args.appName}`,
          new_prefix_path: `/home/player/Games/Prefixes/${args.appName}`,
          sizes: { download_size: 18_400_000_000, disk_size: 31_200_000_000 },
          languages: [],
          dlc: [],
        };
    }
    if (cmd in data.answers) return structuredClone(data.answers[cmd]);
    console.warn(`demo: no answer for ${cmd}`);
    return cmd.startsWith("list_") ? [] : null;
  }

  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => answer(cmd, args),
    transformCallback,
    unregisterCallback: (id) => callbacks.delete(id),
    runCallback: (id, payload) => callbacks.get(id)?.(payload),
    callbacks,
    // The asset protocol: the screenshot server serves the demo artwork under /demo/artwork/.
    convertFileSrc: (path) => (path.startsWith("/demo/") ? path : `/demo/artwork/${encodeURIComponent(path.split("/").pop())}`),
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { windowLabel: "main", label: "main" },
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (_event, id) => callbacks.delete(id),
  };
}
