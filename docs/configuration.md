---
description: >-
  Where Laufzeit keeps its configuration and data, its command-line options and API keys, and what a game launch sets up.
---

# Configuration & files

Where Laufzeit keeps things, its command-line options and API keys, and what a launch sets up. The app
ID is `com.tristan.laufzeit`; its folders follow the XDG base directories under that name.

## Configuration file

`~/.config/com.tristan.laufzeit/config.json` holds:

- games and the prefix list
- the global Performance, Graphics, Overlay and Proton settings
- API keys and the GitHub token (so only you can read the file)
- under `library`: categories, favorites, hidden games and play times
- under `backup`: the automatic backups' settings

The window, the command line and Steam's Laufzeit can use it at once; a `config.json.lock` keeps their
changes from overwriting each other. It's written atomically, so a crash or full disk leaves no half file.

> [!NOTE]
> If it can't be read at start, Laufzeit shows the error and quits **without touching it**. Fix the JSON or
> move the file away to start fresh.

Before a new version first changes the file, it keeps a copy `config.json.before-<version>` (the last
three). An older version drops settings it doesn't know: to go back, quit and put the copy back.

The runners folder has no setting in the app: `runners_dir` in `config.json`. Quit Laufzeit before editing.

## Data

Downloads and generated files are in `~/.local/share/com.tristan.laufzeit/`:

| Path | Contents |
| --- | --- |
| `runners/` | Downloaded runners; any Proton or Wine build put or symlinked here is listed too |
| `prefixes/` | Prefixes of store games (`epic-<app>`, `gog-<id>`, `amazon-<id>`) and of games added without one |
| `artwork/` | SteamGridDB images (by game ID) and store covers (`store-epic-<app>.jpg`, `store-gog-<id>.jpg`, `store-amazon-<id>.jpg`) |
| `backups/` | Automatic backups and the one before every restore; another folder can be picked under **Backup** |
| `saves/<game-id>/` | Save game backups; they stay when the game is removed |
| `logs/<game-id>/` | The last 10 launch logs of each game |
| `logs/prefixes/<prefix>/` | The last 10 logs of setup programs, winetricks and Wine tools |
| `logs/stores/<store>/<app>/` | The last 10 install logs of each store game |

<details>
<summary>Tools, store data and the rest</summary>

| Path | Contents |
| --- | --- |
| `umu-launcher/` | Laufzeit's own umu-launcher, with its version |
| `directx-layers/` | DXVK and VKD3D-Proton for Wine runners, their versions, cached wine-mono installers |
| `winetricks/` | The winetricks script, refreshed weekly |
| `helpers/` | Legendary, gogdl and Nile, one file per pinned version; removed when you disconnect |
| `stores/<store>/install.lock` | Held while a game of the store installs |
| `stores/<store>/updates.json` | Which installed games had an update |
| `stores/epic/` | Legendary's config (`legendary/`, with your Epic login), game list (`library.json`) |
| `stores/gog/` | gogdl's login and manifests (`gogdl/`), account name (`account.json`), `library.json`, shared redistributables (`redist/`) |
| `stores/amazon/` | Nile's config (`nile-config/nile/`: login, game list, installed games, manifests, Amazon Games SDK), `library.json` |
| `exe-icons/` | Icons from the games' `.exe` files |
| `mangohud/`, `vkbasalt/` | Each game's config, written at every launch |
| `shortcut-icons/` | The icon of the *Install Laufzeit* file-manager entry |
| `WebKitCache/`, `storage/`, `localstorage/` | From versions up to 0.2.5; no longer read |

</details>

Caches are in `~/.cache/com.tristan.laufzeit/`:

- `cef/`: the window's Chromium profile (language, library view, caches; see
  [clearing it](troubleshooting.md#clearing-the-browser-data)). Commands and Steam-started games use
  `cef-spare/`.
- `umu-database.json`: the umu database, for a day
- `anticheat.json` (AreWeAntiCheatYet) and `protondb.json` (ProtonDB ratings), for a week

Your own prefixes stay where they are; Laufzeit only remembers their paths.

## Elsewhere on your system

| Path | Written when |
| --- | --- |
| `~/.local/share/umu/` | The Steam Linux Runtime, shared with other umu launchers; follows `UMU_FOLDERS_PATH` and `XDG_DATA_HOME` |
| `~/.local/share/applications/com.tristan.laufzeit.install.desktop` | At every start: *Install Laufzeit* in the file manager's *Open With* menu for `.exe` files |
| `~/.local/share/applications/<game>-<id>.desktop` | **To start menu** on a game. |
| Your desktop folder | **To desktop**; a localized `XDG_DESKTOP_DIR` such as `~/Schreibtisch` counts |
| `~/.steam/root/userdata/<user>/config/shortcuts.vdf` and `grid/` | **Add to Steam**, **Update in Steam** and **Remove from Steam**. The previous file is kept as `shortcuts.vdf.bak`. |
| `$XDG_RUNTIME_DIR/laufzeit/<game-id>.lock` | While a game launches or runs, so it never starts twice |
| `~/.claude/skills/laufzeit/SKILL.md` | Only when you run `laufzeit skill install`: the [Laufzeit skill](cli.md#the-laufzeit-skill) for Claude Code. |
| `/etc/sysctl.d/99-laufzeit-max-map-count.conf` | Only when you click **Increase now** for `vm.max_map_count`, after a password prompt. |

## Command-line options

| Option | Effect |
| --- | --- |
| `laufzeit --launch <game-id>` | Starts the game. If Laufzeit is already open, that window starts it instead. Desktop and menu shortcuts use this. |
| `laufzeit --run <game-id>` | Starts the game without any window and exits when the game does. A failure before the game starts is shown in a dialog. Steam uses this for games added to it. |
| `laufzeit --install <path/to/setup.exe>` | Opens the install dialog for that setup program. The *Install Laufzeit* file-manager entry uses this. |
| `laufzeit game …`, `library …`, `category …`, `store …`, `prefix …`, `runner …`, `umu …`, `backup …`, `skill …` | The command line: everything the window does, from a terminal or a script. See [Command line & AI agents](cli.md). |

A game's ID is its `id` in `config.json`, also in the `Exec=` line of its shortcuts.

## API keys

All optional, stored in `config.json`.

| Key | Where to enter it | What it's for |
| --- | --- | --- |
| [SteamGridDB API key](https://www.steamgriddb.com/profile/preferences/api) | **SteamGridDB** page | Searching artwork, and finding a game's Steam app ID for the protonfixes match |
| [IGDB client ID and secret](https://dev.twitch.tv/console/apps) | **Game info** page | The description, pictures and trailers of games that neither Steam nor their store tells about |
| [RAWG API key](https://rawg.io/apidocs) | **Game info** page | The same, for games IGDB doesn't have either |
| [GitHub personal access token](https://github.com/settings/tokens), no scopes | **Runners** page, *GitHub* section | Raising GitHub's API limit from 60 to 5000 requests per hour for runner, umu and DXVK downloads |

## What a launch sets up

For reading a game's log or repeating a launch by hand.

**The command**, from the outside in, each part only when it's enabled and available:

1. `gamescope [-w W] [-h H] [-W W] [-H H] [-S integer] [-F FILTER] [--sharpness N] [-r FPS] [-f] [--hdr-enabled] [--adaptive-sync] [--force-grab-cursor] [--mangoapp] [your own options] --`
2. the program the game is started through
3. `systemd-inhibit --what=idle:sleep --`, for *Prevent sleep*
4. `powerprofilesctl launch --profile performance`, for the performance power profile
5. `mako-launch --`, for frame generation
6. `umu-run` for a Proton runner, or the runner's `wine` for a Wine runner
7. the game's `.exe` and its launch arguments

**The environment:**

| Variable | Set to |
| --- | --- |
| `WINEPREFIX` | The game's prefix |
| `WINEDLLOVERRIDES` | Always `winemenubuilder.exe=`, so Wine doesn't add menu entries and file associations for what runs in the prefix. For a Wine runner also the DXVK and VKD3D-Proton DLLs as native-then-builtin. |
| `PROTONPATH` | The Proton runner (Proton only) |
| `GAMEID`, `STORE` | The game's protonfixes match (Proton only) |
| `PROTON_*` | The Proton switches set to On (`1`) or Off (`0`) |
| `FSR4_MODEL` | The FSR 4 model, unless it's left on *Automatic* (Proton only) |
| `MAKO_ENV`, `MAKO_FRAME_GENERATION_MODEL`, `MAKO_MULTIPLIER`, `MAKO_FG_MODE` | With frame generation enabled |
| `DXVK_CONFIG` | `dxvk.maxFrameRate` from the game's `DXVK_FRAME_RATE`, for a Wine runner: DXVK 3 no longer reads that variable |
| `WINEDEBUG` | `-all` for a Wine runner, which keeps Wine's debug output from slowing games down |
| `MANGOHUD`, `MANGOHUD_CONFIGFILE` | With the overlay enabled |
| `ENABLE_VKBASALT`, `VKBASALT_CONFIG_FILE` | With vkBasalt enabled |
| `DXVK_HDR` | `1` with Gamescope's HDR, so games offer it |
| `DRI_PRIME`, `MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE` | With a graphics card chosen, unless NVIDIA's own driver runs it |
| `__NV_PRIME_RENDER_OFFLOAD`, `__GLX_VENDOR_LIBRARY_NAME`, `__VK_LAYER_NV_optimus` | With such an NVIDIA card chosen |
| `LD_PRELOAD` | `libgamemodeauto.so.0` with GameMode. An `LD_PRELOAD` Laufzeit itself was started with (such as Steam's overlay) is kept. |

With Gamescope, the MangoHud and vkBasalt variables only go to the game inside it, so they don't
apply to Gamescope's own output a second time.

The game's own environment variables come last and win, except `WINEDLLOVERRIDES` and `LD_PRELOAD`,
which are appended to.

Before a game's first launch, Laufzeit sets up the prefix: with umu's `createprefix` for Proton (the Steam
Runtime download shows as *Starting…*), or `wineboot`, the matching wine-mono, DXVK and VKD3D-Proton for
Wine.

## Backing up and resetting

- **Back up:** **Settings › Backup** or `laufzeit backup create`
  ([Backup and restore](user-guide.md#backup-and-restore)): one file with `config.json`, artwork and exe
  icons. Copying `~/.config/com.tristan.laufzeit/config.json` and
  `~/.local/share/com.tristan.laufzeit/artwork/` works too. Save games are
  [backed up per game](user-guide.md#save-games).
- **Automatic backups:** weekly by default, and before every restore, the newest 4 kept (adjustable, or turned off under **Backup**), in
  `~/.local/share/com.tristan.laufzeit/backups/` or your folder (in a `laufzeit-<computer>` subfolder).
- **Start over:** quit Laufzeit and remove `~/.config/com.tristan.laufzeit/`, and
  `~/.local/share/com.tristan.laufzeit/` to free the space of runners and caches. Prefixes and games stay.
