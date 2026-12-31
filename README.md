<div align="center">

<h1>Your Windows games on Linux. One library, one click.</h1>

<img src="docs/demo.webp" alt="Laufzeit in motion: the library, the page of a game with its description and pictures, the statistics, and Big Picture with a controller" width="900">

**A native game launcher for Linux that sets up Wine and Proton for you.**

Your library with covers, descriptions and trailers. Epic, GOG and Amazon next to your own games.
Proton-GE in one click, MangoHud and Gamescope without a start script, and a Big Picture view for the
couch. And if you like, an AI agent sets your games up for you.

**[⬇️ Download](https://github.com/firsttris/laufzeit/releases/latest)** &nbsp;·&nbsp; **[Tour in pictures](https://firsttris.github.io/laufzeit/)** &nbsp;·&nbsp; **[Getting started](https://firsttris.github.io/laufzeit/getting-started.html)**

[![Release](https://img.shields.io/github/v/release/firsttris/laufzeit?logo=github&label=release)](https://github.com/firsttris/laufzeit/releases/latest)
[![CI](https://github.com/firsttris/laufzeit/actions/workflows/ci.yml/badge.svg)](https://github.com/firsttris/laufzeit/actions/workflows/ci.yml)
[![Downloads](https://img.shields.io/github/downloads/firsttris/laufzeit/total?logo=github&label=downloads)](https://github.com/firsttris/laufzeit/releases)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue)](LICENSE)
[![Docs](https://img.shields.io/badge/Docs-firsttris.github.io%2Flaufzeit-ff7a2f?logo=astro&logoColor=white)](https://firsttris.github.io/laufzeit/)
![Platform: Linux](https://img.shields.io/badge/Platform-Linux-1f2937?logo=linux&logoColor=white)

[Why?](#why-laufzeit) •
[Quick start](#quick-start) •
[Screenshots](#screenshots) •
[Features](#features) •
[Let an agent do it](#let-an-agent-do-it) •
[FAQ](#faq) •
[Development](#development)

<sub>🇩🇪 Laufzeit startet deine Windows-Spiele unter Linux mit Wine und Proton: eine Bibliothek für eigene Spiele und die von Epic, GOG und Amazon, mit Covern, Trailern und Big Picture. Die App gibt es auf Deutsch und Englisch.</sub>

</div>

## Why Laufzeit?

**Your Windows games next to your Steam library, without editing launch scripts.**

Steam runs the games you bought on Steam. Everything else, from GOG and Epic to itch.io, old CD games
and the odd standalone installer, usually means a prefix by hand, a Proton build from GitHub, a
start script and an evening in forums. Laufzeit does that part and puts all of them into one library.

**For whom?** Linux players with games outside Steam, on a desktop, a laptop or a handheld with
Bazzite or SteamOS. If you know [Lutris](https://lutris.net/), [Bottles](https://usebottles.com/),
[Heroic](https://heroicgameslauncher.com/) or [PortProton](https://linux-gaming.ru/), Laufzeit covers
the same ground with a focus on prefixes, and uses theirs as they are.

- **A page for every game**: description, pictures and trailers, how well it runs on ProtonDB, your
  play time, and the settings you change most
- **From the couch**: [Big Picture](https://firsttris.github.io/laufzeit/user-guide.html#big-picture)
  with large covers for a controller, which opens by itself in Game Mode
- **Proton the way Steam runs it**: umu-launcher in the Steam Linux Runtime, with
  [protonfixes](https://github.com/Open-Wine-Components/umu-protonfixes) found by itself
- **Your prefixes stay yours**: existing ones are used where they are, and nothing deletes a game,
  a prefix or a save game on its own
- **An agent can help, if you want**: everything the window does also works on the
  [command line](https://firsttris.github.io/laufzeit/cli.html), so Claude Code or another agent can
  add, fix and test your games
- **Open source, no account**: GPL-3.0, no telemetry, downloads checksum-verified from their own releases

## Quick start

Download a package from the [latest release](https://github.com/firsttris/laufzeit/releases/latest):

| Package | For | Install |
|---|---|---|
| `.AppImage` | Any distribution | `chmod +x laufzeit_*.AppImage && ./laufzeit_*.AppImage` |
| `.deb` | Debian, Ubuntu, Linux Mint, Pop!_OS | `sudo apt install ./laufzeit_*_amd64.deb` |
| `.rpm` | Fedora, openSUSE, Nobara | `sudo dnf install ./laufzeit-*.x86_64.rpm` |
| `.flatpak` | Any distribution with Flatpak, including Bazzite and SteamOS | `flatpak install --user ./laufzeit_*_x86_64.flatpak` |

Laufzeit tells you when there is a new version and installs it at the click of a button (the Flatpak
leads you to the download).

Choose the way that suits you:

- **In the window:** **Add game**, choose the game's `.exe` and press **Play**. The dialog downloads a
  runner if you have none. The [getting started guide](https://firsttris.github.io/laufzeit/getting-started.html)
  walks through the first game.
- **From a setup file or a disc:** **Run setup file** in the library, open the installer with
  *Install Laufzeit* from your file manager's *Open With* menu, or run `laufzeit game install
  ~/Downloads/setup.exe --prefix ~/Games/prefixes/game`.
- **From your stores:** connect Epic Games, GOG or Amazon under **Stores** and install with one click.
- **From an agent:** run `laufzeit skill install` once, start Claude Code on your desktop and say:
  *"Add all games under `/mnt/games/` to Laufzeit and check whether each one starts."*

You need Linux on x86_64 with a Vulkan driver (Mesa or NVIDIA) and the 32-bit graphics libraries
your distribution packages for Steam. Laufzeit downloads umu-launcher, runners, DXVK, VKD3D-Proton,
wine-mono and winetricks itself when they're first needed; MangoHud, GameMode, Gamescope and vkBasalt
are optional.

> [!IMPORTANT]
> Save games live inside each game's prefix (`drive_c/users/…`). Removing a game or a prefix from
> Laufzeit never deletes them, but deleting the prefix folder does: copy the saves first. Before
> larger changes to your library, run `laufzeit backup create`
> ([Backup and restore](https://firsttris.github.io/laufzeit/user-guide.html#backup-and-restore)).

## Screenshots

<table>
  <tr>
    <td colspan="2"><a href="docs/screenshot-library.png?raw=true"><img src="docs/screenshot-library.png" alt="The library with covers, Continue playing, categories as chips, and the ProtonDB rating on the cards"></a><br><sub><b>Library</b>: covers, categories and the compatibility of every game at a glance</sub></td>
  </tr>
  <tr>
    <td width="50%"><a href="docs/screenshot-game.png?raw=true"><img src="docs/screenshot-game.png" alt="The page of a game: artwork, description, pictures, developer and genres, play time and how well it runs"></a><br><sub><b>The game's page</b>: description, trailers, pictures, play time and compatibility</sub></td>
    <td width="50%"><a href="docs/screenshot-big-picture.png?raw=true"><img src="docs/screenshot-big-picture.png" alt="Big Picture: large covers in rows, with the picture and the description of the chosen game above them"></a><br><sub><b>Big Picture</b>: for a controller, the TV and the Steam Deck</sub></td>
  </tr>
  <tr>
    <td width="50%"><a href="docs/screenshot-downloads.png?raw=true"><img src="docs/screenshot-downloads.png" alt="Downloads: two store games installing with their progress"></a><br><sub><b>Downloads</b>: store games installing</sub></td>
    <td width="50%"><a href="docs/screenshot-runner-downloads.png?raw=true"><img src="docs/screenshot-runner-downloads.png" alt="Download runner: Proton-GE versions with date and size, Wine and Proton-CachyOS as tabs"></a><br><sub><b>Runners</b>: Proton-GE, Proton-CachyOS and Wine in one click</sub></td>
  </tr>
  <tr>
    <td width="50%"><a href="docs/screenshot-settings.png?raw=true"><img src="docs/screenshot-settings.png" alt="The overlay settings: MangoHud presets, a live preview, position, colors and the values to show"></a><br><sub><b>Overlay</b>: MangoHud with presets and a live preview</sub></td>
    <td width="50%"><a href="docs/screenshot-statistics.png?raw=true"><img src="docs/screenshot-statistics.png" alt="Statistics: play time in total and per day, and the games played most"></a><br><sub><b>Statistics</b>: how much you played, and what</sub></td>
  </tr>
</table>

<sub>The games in these pictures are made up, artwork included (`bun run screenshots`). Your library shows the real covers, descriptions and trailers.</sub>

## Features

In short per area; the details are on the linked page of the [documentation](https://firsttris.github.io/laufzeit/).

| Area | What Laufzeit does |
|---|---|
| 🎮 [Library](https://firsttris.github.io/laufzeit/user-guide.html#the-library) | Grid and list with search, card size and sorting, *Continue playing*, installed and store games in their own sections, play time and [statistics](https://firsttris.github.io/laufzeit/user-guide.html#statistics), a page per game with description, pictures and quick settings, [Big Picture](https://firsttris.github.io/laufzeit/user-guide.html#big-picture) for a controller, launch arguments and environment variables |
| 🗂️ [Organizing](https://firsttris.github.io/laufzeit/user-guide.html#favorites-categories-and-hidden-games) | Your own categories (*Kids*, *Co-op*, …), favorites and hidden games as chips above the library; a game can be in several categories |
| 🩺 [Compatibility](https://firsttris.github.io/laufzeit/user-guide.html#the-games-page) | The [ProtonDB](https://www.protondb.com) rating and whether umu-protonfixes has fixes, on every card; test results (works, with issues, broken) with a note |
| 📦 [Installers](https://firsttris.github.io/laufzeit/user-guide.html#installing-a-game-from-its-setup-program) | Setup files and disc images run in the prefix you choose, from the app, the command line or your file manager's *Open With*; the shortcut they create becomes the game |
| 🛒 [Stores](https://firsttris.github.io/laufzeit/user-guide.html#stores-epic-games-gog-amazon) | Epic Games, GOG and Amazon Games in the library, installed with one click into a prefix of their own; a *Downloads* page with speed and time left; powered by [Legendary](https://github.com/Heroic-Games-Launcher/legendary), [gogdl](https://github.com/Heroic-Games-Launcher/heroic-gogdl) and [Nile](https://github.com/imLinguin/nile) |
| 🍷 [Prefixes](https://firsttris.github.io/laufzeit/user-guide.html#prefixes) | Create new ones or use those of Steam, Lutris, Bottles and PortProton; listed by the games that use them, with filters for a few hundred; [winetricks](https://github.com/Winetricks/winetricks), `winecfg` and `regedit` from the app |
| ⬇️ [Runners](https://firsttris.github.io/laufzeit/user-guide.html#runners) | Proton-GE, Proton-CachyOS and Wine (Kron4ek) from their GitHub releases, checksum-verified; any build in the runners folder shows up too |
| 🚀 [Launching](https://firsttris.github.io/laufzeit/configuration.html#what-a-launch-sets-up) | Proton through umu-launcher in the Steam Linux Runtime with the UMU ID looked up; Wine with DXVK, VKD3D-Proton and wine-mono set up by itself |
| 🎛️ [Tuning](https://firsttris.github.io/laufzeit/user-guide.html#game-settings) | [MangoHud](https://github.com/flightlessmango/MangoHud) with presets and a live preview, [Gamescope](https://github.com/ValveSoftware/gamescope), [GameMode](https://github.com/FeralInteractive/gamemode), [vkBasalt](https://github.com/DadSchoorse/vkBasalt), frame generation with [MAKO](https://github.com/eugeniosegala/MAKO), power profiles and every `PROTON_*` switch; set once for all games, changed per game |
| 🖼️ [Artwork and Steam](https://firsttris.github.io/laufzeit/user-guide.html#artwork) | Covers, icons, heroes and logos from [SteamGridDB](https://www.steamgriddb.com/); any game as a non-Steam game in Steam, artwork included, for Big Picture and Game Mode |
| ⌨️ [Command line](https://firsttris.github.io/laufzeit/cli.html) | Everything the window does as `laufzeit game …`, `prefix …`, `runner …`, `store …`, `category …`, with `--json` for scripts and agents; an open window shows the changes right away |
| 💾 [Backup](https://firsttris.github.io/laufzeit/user-guide.html#backup-and-restore) | The library, every setting, categories, play times and artwork in one file; a backup before every restore, and automatically every week |

Also: [desktop and app menu shortcuts](https://firsttris.github.io/laufzeit/user-guide.html#shortcuts),
a [tray icon](https://firsttris.github.io/laufzeit/user-guide.html#the-tray-icon) with the running games and a way to stop a hung one,
the [logs](https://firsttris.github.io/laufzeit/user-guide.html#logs) of the last 10 runs per game and prefix,
a `vm.max_map_count` check, and the app in [English and German](https://firsttris.github.io/laufzeit/user-guide.html#language).

## Let an agent do it

**Optional, and handy with a big library: an AI agent sets your games up, and Laufzeit runs them.** The agent
works through the same commands as the window and writes down what it found; playing needs no AI at
all.

Install the [Laufzeit skill](https://firsttris.github.io/laufzeit/cli.html#the-laufzeit-skill) once, and
[Claude Code](https://claude.com/claude-code) knows how to work with Laufzeit from the start:

```bash
laufzeit skill install
```

| Task | Tell your agent, for example |
|---|---|
| **Set games up** | *"Add every game under `~/Games`, with Proton-GE, one prefix per game, the right protonfixes and artwork."* |
| **Install from a setup file or disc** | *"Install the game from `~/ISOs/GAME.iso` into its own prefix."* |
| **Install from your stores** | *"Connect my GOG account and install all my GOG games rated Gold or better on ProtonDB."* |
| **Move games over** | *"These games come with their own Wine and start scripts. Move them to Proton, keep the fixes from the scripts and copy my save games."* |
| **Fix games** | *"Fallout 4 crashes on start. Read its latest log and fix it."* |
| **Test games** | *"Add all games under `/mnt/games/` and check whether each one starts."* |
| **Organize the library** | *"Create the categories Kids and Adults and sort all my games into them."* |

```mermaid
sequenceDiagram
  actor You
  participant Agent as Your agent
  participant Laufzeit
  participant Game
  You->>Agent: “Add all games under /mnt/games/ and check that each one starts”
  Agent->>Laufzeit: runner download, umu search, game add, game artwork
  Laufzeit-->>You: the window shows each game right away
  loop per game
    Agent->>Laufzeit: game launch
    Laufzeit->>Game: Proton through umu-launcher
    Agent->>Game: screenshot (computer-use tool)
    Agent->>Laufzeit: game log, game edit, library test-status
  end
  Agent-->>You: what runs, what doesn't, and why
```

1. **Set up:** the agent looks at your game folders, downloads a runner, finds each game's protonfixes
   match and adds it with its own prefix, winetricks packages and artwork.
2. **Fix:** when a game doesn't start, it reads the log with `laufzeit game log <game> --print` and
   changes the setup (environment variables, DLL overrides, launch arguments) until it does.
3. **Test:** with a computer-use tool for the Linux desktop it starts each game, looks at the screen
   and marks it as working, working with issues or broken, with a note on what it saw
   ([Testing games on screen](https://firsttris.github.io/laufzeit/cli.html#testing-games-on-screen)).
4. **Remember:** what it found (an offline login, why a setting is needed) goes into the game's notes,
   for you and the next agent.

Store logins stay with you: you sign in in the browser and hand the agent what the page shows. More in
[Working with an AI agent](https://firsttris.github.io/laufzeit/cli.html#working-with-an-ai-agent).

## Laufzeit and the alternatives

All of them are good launchers; Laufzeit's focus is prefixes, with a command line that also lets an agent do the work.

| | What it is | Next to Laufzeit |
|---|---|---|
| **Steam** | Valve's store, with Proton built in | Keep it for your Steam games. Laufzeit adds everything else to Steam as non-Steam games, artwork included, and can use Steam's prefixes |
| **Lutris** | Launcher with install scripts from its community | Its games can be imported, with prefixes and play times; Laufzeit sets games up by itself or through an agent instead of scripts |
| **Heroic** | Launcher for Epic, GOG and Amazon | Its games can be imported; Laufzeit uses the same tools (Legendary, gogdl, Nile) for these stores, next to your own games, discs and installers |
| **Bottles** | Wine environments ("bottles") for apps and games | Its bottles can be imported as prefixes; Laufzeit adds Proton through umu, store games and a library |
| **PortProton** | Proton-based launcher | Its prefixes can be imported |

## FAQ

<details>
<summary><b>What does Laufzeit cost?</b></summary>

Nothing. Laufzeit is open source under the GPL-3.0, with no account and no subscription.
</details>

<details>
<summary><b>Does it replace Steam's Proton?</b></summary>

No. For games you own on Steam, Steam's own Proton is the simplest choice. Laufzeit is for everything
else: GOG, Epic, Amazon, itch.io, EA, Ubisoft and Battle.net installers, standalone games and old CD
games. You can still add them to Steam through Laufzeit, to play them in Big Picture or Game Mode.
</details>

<details>
<summary><b>Which agent can I use?</b></summary>

Any agent that can run commands in a terminal on your desktop. Laufzeit comes with a skill for
[Claude Code](https://claude.com/claude-code) (`laufzeit skill install`); `laufzeit skill show` prints
it for agents that read skills from elsewhere. Without an agent, the window does all of it too.
</details>

<details>
<summary><b>Is it safe to let an agent run my library?</b></summary>

The agent works through Laufzeit's commands, which never delete a game's files, a prefix or a save
game; the one exception is uninstalling a store game, as in the window. Removing a game or a prefix
only takes it off Laufzeit's lists. Larger changes start with `laufzeit backup create`, which a
restore undoes, and store logins stay with you in the browser.
</details>

<details>
<summary><b>Does it work on the Steam Deck or Bazzite?</b></summary>

It is made for them, as Flatpak or AppImage: install it in Desktop Mode, then add your games to Steam
through Laufzeit, or add Laufzeit itself as a non-Steam game. In Game Mode it opens in
[Big Picture](https://firsttris.github.io/laufzeit/user-guide.html#big-picture). That view is new, and
[reports from real devices](https://github.com/firsttris/laufzeit/issues) are very welcome.
</details>

<details>
<summary><b>Can I use my games and prefixes from Lutris, Bottles, Heroic or PortProton?</b></summary>

Yes. **Add game** → **Import…** takes over the games of Heroic and Lutris. For the others, add the prefix folder under **Prefixes** and point the game at it. Laufzeit uses it as it is and
doesn't move or convert anything.
</details>

<details>
<summary><b>Does Laufzeit send any data anywhere?</b></summary>

Only what its features need: release lookups and downloads from GitHub, wine-mono from WineHQ, the umu
database, ProtonDB ratings, AreWeAntiCheatYet's list, your stores when you connect them, and SteamGridDB, IGDB and
RAWG when you set their API keys. There is no telemetry.
</details>

<details>
<summary><b>Why the name?</b></summary>

*Laufzeit* is German for *runtime*, which is what it gives your games.
</details>

## Documentation

Everything in detail, with search: **https://firsttris.github.io/laufzeit/**. To begin,
[Getting started](https://firsttris.github.io/laufzeit/getting-started.html) and the
[User guide](https://firsttris.github.io/laufzeit/user-guide.html); for agents and scripts the
[Command line](https://firsttris.github.io/laufzeit/cli.html); where things are stored in
[Configuration & files](https://firsttris.github.io/laufzeit/configuration.html); and when something
doesn't run, [Troubleshooting & FAQ](https://firsttris.github.io/laufzeit/troubleshooting.html).

## Development

[![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Tauri](https://img.shields.io/badge/Tauri-24c8db?logo=tauri&logoColor=white)](https://tauri.app)
[![Svelte](https://img.shields.io/badge/Svelte%205-ff3e00?logo=svelte&logoColor=white)](https://svelte.dev)
[![TypeScript](https://img.shields.io/badge/TypeScript-3178c6?logo=typescript&logoColor=white)](https://www.typescriptlang.org)
[![Bun](https://img.shields.io/badge/Bun-000000?logo=bun&logoColor=white)](https://bun.sh)

Laufzeit is a [Tauri](https://tauri.app/) app: a Rust backend with a SvelteKit frontend. You need Rust
via [rustup](https://rustup.rs/), [Bun](https://bun.sh/) and Tauri's system libraries
([Building from source](https://firsttris.github.io/laufzeit/development.html#building-from-source)).

```bash
bun install
bun run tauri dev     # development build with hot reload
bun run tauri build   # release binary and bundles
```

How it is put together, the checks CI runs and how translations work are in
[Development](https://firsttris.github.io/laufzeit/development.html).

| Part | Contents |
|---|---|
| `src-tauri/src/commands` | One module per area: games, prefixes, runners, stores, launching, Steam, SteamGridDB, backup |
| `src-tauri/src/cli.rs` | The command line (`laufzeit game …`), with JSON output |
| `src` | The window in SvelteKit and Svelte 5; one store module per backend area |
| `messages` | UI texts in English and German (Paraglide JS) |
| `skills/laufzeit` | The Agent Skill that `laufzeit skill install` writes |
| `flatpak` | The Flatpak manifest, built offline from source |
| `docs`, `website` | This documentation, and the website built from it ([Astro Starlight](https://starlight.astro.build/)) |

## Contributing

Bug reports, ideas and pull requests are welcome. Please open an
[issue](https://github.com/firsttris/laufzeit/issues) first for larger changes. The
[development guide](https://firsttris.github.io/laufzeit/development.html) explains how to set up the
project, which checks CI runs, and how texts and translations work. You don't have to write code: a
report of which games run, and how, helps just as much.

---

<div align="center">

⭐ **Like Laufzeit?** A [star on GitHub](https://github.com/firsttris/laufzeit) helps others find it.

[Report a bug](https://github.com/firsttris/laufzeit/issues/new) &nbsp;·&nbsp; [Request a feature](https://github.com/firsttris/laufzeit/issues/new) &nbsp;·&nbsp; [Documentation](https://firsttris.github.io/laufzeit/) &nbsp;·&nbsp; [Releases](https://github.com/firsttris/laufzeit/releases)

<sub>License: <a href="LICENSE">GPL-3.0</a> · © Tristan Teufel and contributors<br>
Changed versions you pass on must stay under the GPL and come with their source code; a commercial license without these obligations is available via <a href="https://teufel-it.de">teufel-it.de</a>.<br>
Laufzeit is not affiliated with Valve, Steam, WineHQ, CodeWeavers, SteamGridDB, IGDB, RAWG, Epic Games, GOG or Amazon.</sub>

</div>
