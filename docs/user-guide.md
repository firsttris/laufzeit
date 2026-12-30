---
description: >-
  How to use Laufzeit: library, stores, prefixes, runners, game settings, artwork, Steam, backups and save games.
---

# User guide

Everything Laufzeit does, by topic. New here? Start with [Getting started](getting-started.md).

## The library

The **Library** shows your games as cover cards (grid view) or a compact list (list view).

- **View:** two buttons at the right of the toolbar, the slider next to them for the card size.
- **Search** by name; `/` jumps to it.
- **Sort** by name, last played, date added, play time or runner.
- **Sections:** **Continue playing**, **Installed** and **In your stores** (not installed yet). Click a
  title to fold one away.

Laufzeit remembers view, sort, filters and card size. A game without a SteamGridDB or store cover shows the
icon from its `.exe`.

### Favorites, categories and hidden games

The chips above the games pick what you see: **All**, **Favorites**, your categories, the test results
and **Hidden**, each with its number of games.

- **Favorites**: the star on a card or row.
- **Categories**: **Category** (with the plus) creates one, such as *Kinder* or *Koop*; the gear renames
  and deletes. Add a game on its page. An AI agent can sort a whole library, see
  [Command line](cli.md#library-categories-and-favorites).
- **Hidden**: hide a game on its page, say a store giveaway you won't play.
- **Test status**: a symbol at the top left of a cover says how a tested game ran: ✓ works, ! works
  with issues, ✕ broken; hover for note and date. An AI agent sets it when
  [testing your games](cli.md#testing-games-on-screen). The symbol fades once the game's runner or
  program changes. Chips such as **✓ Works** filter by it.

### The game's page

Click a cover (or right-click a card or row): artwork, description with pictures and trailers, what the
game needs, and **Play** or **Install**. **Library** at the top, `Esc` or the mouse's back button lead
back.

The boxes on the right:

- **Info**: Steam users' rating, Metacritic score, tags, makers, how it's played, controller and HDR
  support, and whether it asks for another account or has copy protection such as Denuvo.
- **Compatibility**: [how well it runs](#how-well-it-runs).
- **Quick settings** for this game, from its next start: runner, FPS display, GameMode, Gamescope.
  *All settings* opens the rest, see [Game settings](#game-settings).
- **Notes**: click the pencil, see [Notes](#notes).
- **Setup**: opens the game's folder and its prefix in the file manager. **Show in prefixes** leads to
  [the prefixes page](#the-prefixes-page).

#### Where the description comes from

Description, pictures, trailers and *Info* come from Steam's store, or from GOG or Epic if you have the
game there. Opening the page asks Steam (and GOG for a GOG game) by the game's number or name, sends
nothing else, and keeps the answer for 30 days.

- **More sources**, for games Steam doesn't have: enter free keys on the **Game info** page. Both
  answer in English only.
  - **IGDB** (Twitch): needs a Twitch account with two-factor authentication. Register an application in
    the [developer console](https://dev.twitch.tv/console/apps) with redirect URL `http://localhost`
    and client type *Confidential*, then enter client ID and secret. Its trailers open on YouTube in
    your browser.
  - **RAWG**: asked when IGDB doesn't have the game. Key at [rawg.io/apidocs](https://rawg.io/apidocs).

  They're only asked about games none of Steam, GOG or Epic knows, and only a game of the same name
  counts. Laufzeit then looks again after 3 days.
- **Wrong game?** If two games share a name, click it in *Info* and pick yours, or paste its Steam
  link. Description, pictures, ProtonDB rating and, if set with a Steam app ID, the
  [protonfixes match](#proton) follow. **None of these, not on Steam** removes Steam's description.
- A hero picture you picked under [Artwork](#artwork) replaces the store's.
- **About the game** (the makers' pictures and clips) is folded; **Show more** opens it. Its silent clips
  don't play if your desktop reduces animations.

#### How well it runs

- **ProtonDB**: the rating on [ProtonDB](https://www.protondb.com), Platinum to Borked, for a UMU ID
  that is a Steam app ID, or a game picked under **Wrong game?**.
- **umu fix**: umu-protonfixes has fixes and applies them at launch.
- **Anti-cheat**: whether an online game's anti-cheat lets it run on Linux, from
  [AreWeAntiCheatYet](https://areweanticheatyet.com). Check before you download.

The ProtonDB rating also shows on cards, and both in the list view. Play time counts every launch,
also from Steam.

#### Notes

For an offline login, why a setting is needed, where the config file lives. The buttons make headings,
bold, lists, checklists and code, with a preview. It's Markdown: `# Heading`, `**bold**`, `- item`,
`- [ ] to do`, `` `code` ``, `[text](https://…)`; a line ending in `:` is a heading too. `Ctrl+S` saves.

> [!WARNING]
> Notes are plain text in `config.json`: keep real passwords out.

### Statistics

**Statistics** in the sidebar shows play time in total, over the last 7 days, per day for 30 days, and
which games most. Days are counted only since the version that brought this page.

### Updating Laufzeit

A new version shows as a button at the bottom of the sidebar: it shows what's new, **Update now**
installs it, **Restart Laufzeit** starts it. The version number below opens the same window.

- **AppImage**: replaced in place under its old name; its folder must be writable.
- **`.deb`** and **`.rpm`**: installed by your package manager, which asks for your password.
- **Image-based systems** (Fedora Silverblue, Kinoite, Bazzite): an installed `.rpm` can't update
  itself; use the AppImage or Flatpak.
- **Flatpak**: can't update itself; the button leads to the release.

Updates are signed, and nothing with a wrong signature is installed. Laufzeit asks GitHub on start and
once a day; you can switch that off in the same window.

### Keyboard and gamepad

- **Keyboard**: `/` searches, arrows move between covers, Enter opens a game, Esc goes back.
- **Gamepad**: D-pad or left stick moves, **A** presses, **B** goes back, shoulder buttons switch
  pages. Only while Laufzeit's window has the focus. Text needs a keyboard.

### Big Picture

**Big Picture** at the bottom of the sidebar is the view for the couch: full screen, large covers in
rows (*Continue playing*, favorites, installed, your stores). **A** opens a game's page, **B** goes
back, shoulder buttons jump between rows, *Desktop view* leads back. A game that didn't start is
marked **Error**; its page says why.

In the **Steam Deck's Game Mode** and other Gamescope sessions Laufzeit starts in this view: add it to
Steam as a non-Steam game. To type, open Steam's keyboard with **Steam + X**.

### Downloads

**Downloads** in the sidebar lists running store installs with speed and time left, failed ones to
retry, and cancelled ones to resume or delete. The number next to it counts running and failed.
**Updates** lists store games with a newer version, see [Updating and repairing](#updating-and-repairing).

### Store games, Stop and the card menu

With a [store connected](#stores-epic-games-gog-amazon), the library also shows its games you haven't
installed, with muted covers and **Install**, under **In your stores**. Chips filter by source, and
each card names its store.

| State | What you see |
| --- | --- |
| **Starting…** | Preparing the launch; the first time with downloads and prefix setup, a few minutes. Click to cancel. |
| **Running** | The game runs; the play button is a stop button. |
| **Error** | The launch failed or the game exited with an error: message and **Show log** below. |

> [!CAUTION]
> **Stop** ends the game's whole session (process tree, umu container or Wine session) the hard way:
> unsaved progress is lost. Other games in the same prefix go on, and so does a web page the game opened.

A game whose launcher closes itself counts as running until the game ends.

The **⋮** menu of a card (on hover) or row:

- **Show notes** (only with notes, see [Notes](#notes)) and **Select artwork** (see [Artwork](#artwork))
- **Edit game**: the dialog you added it with
- **Show in file manager**: the game's folder, its `.exe` selected
- **To desktop** / **To start menu**: see [Shortcuts](#shortcuts)
- **Add to Steam** / **Update in Steam** / **Remove from Steam**: see [Steam integration](#steam-integration)
- **Remove**: takes the game from the library with its logs, artwork, shortcuts and settings files.
  Prefix and game files stay. Not while it runs.
- **Uninstall** (store games, instead of **Remove**): deletes the game's files too. If they're missing
  (say the drive isn't connected), Laufzeit asks whether to only remove it from the library. It stays
  in your store library.

## Adding and editing games

**Add game** only needs the **Program (.exe)**: the game gets its own prefix and the newest runner.
**Prefix, runner and more settings** opens the rest, as when editing. The **General** tab:

| Field | Notes |
| --- | --- |
| **Name** | From the file name (`BaldursGate3.exe` becomes *Baldurs Gate 3*). |
| **Program (.exe)** | The executable; its icon becomes the game's icon. |
| **Prefix** | See [Prefixes](#prefixes). |
| **Runner** | Proton or Wine build, see [Runners](#runners). |
| **Environment variables** | `KEY=VALUE`, one per line. They win over every switch in other tabs; `WINEDLLOVERRIDES` and `LD_PRELOAD` are added to Laufzeit's values. |
| **Launch arguments** | For the `.exe`, such as `--launcher-skip -dx11`. Quote spaces: `-path "C:\My Game"`. |
| **Own commands** | **Start the game through**: a program that starts the game, such as `obs-gamecapture`. **Before the game** and **After the game**: shell commands with the game's variables, waited for, output in the game's log; a failure doesn't stop the game. |
| **Notes** (own tab) | See [Notes](#notes). Plain text in `config.json`: no real passwords. |

**Performance**, **Graphics**, **Overlay** and (Proton runners) **Proton** override the global
[game settings](#game-settings) for this game.

## Importing from Heroic and Lutris

**Add game** → **Import…** lists the Windows games [Heroic](https://heroicgameslauncher.com/) and
[Lutris](https://lutris.net/) installed, from normal installs and Flatpaks; pick the ones you want.

- Comes along: prefix (with saves), variables, arguments, DLL overrides and play time.
- The runner stays if Laufzeit has one of that name, else the newest Proton.
- Not taken over: Gamescope, wrapper scripts and the like; set them under **Settings**.
- Nothing is moved or changed; the game still works in the other launcher.
- Imported store games start without the store's login. If one needs it, connect the account under
  **Stores** and install it from there.

## Installing a game from its setup program

1. Click **Run setup file** and choose the `.exe`, `.msi` or disc image (`.iso`). Or right-click it in
   your file manager → **Open With** → **Install Laufzeit**: the **Install with Laufzeit** dialog opens,
   in the running window if there is one.
2. Click **Run setup**. The game gets a new prefix and the newest runner unless you choose others (**+**
   creates a prefix in your folder). The prefix is prepared first.
3. Go through the installer; the dialog stays open.
4. Pick the shortcut the installer created (desktop or start menu), or choose the `.exe`.
5. Check the game dialog and click **Add**. Closing it asks first.

If there's no shortcut or setup failed, **Show setup log** has the installer's output.

In a terminal, [`laufzeit game install`](cli.md#installing-from-a-setup-file-or-a-disc) does this in one
step, and can pick another installer on a disc. A disc image is mounted and unmounted for you.

## Stores (Epic Games, GOG, Amazon)

Install and play the games of your **Epic Games Store**, **GOG** and **Amazon Games** (Prime Gaming)
accounts, with the same prefixes, runners and settings as your other games.

Laufzeit uses the tools of the [Heroic Games Launcher](https://heroicgameslauncher.com/):
[Legendary](https://github.com/legendary-gl/legendary) (Epic),
[gogdl](https://github.com/Heroic-Games-Launcher/heroic-gogdl) (GOG) and
[Nile](https://github.com/imLinguin/nile) (Amazon). Each is downloaded when you connect, at a pinned
version checked against its SHA-256, and deleted when you disconnect. Legendary and gogdl need
**Python 3**; Nile brings its own.

### Connecting your account

Open **Settings › Stores**. Either way you sign in once; the tool renews the login.

- **Connect**: a window of Laufzeit's own takes the code by itself and closes. It keeps no cookies, and
  its pages can't reach Laufzeit. Browser password managers and "Sign in with Google" don't work there.
- **Connect in the browser**: your own browser, any sign-in option, and you copy the code back:

1. Click **Connect in the browser** and sign in.
2. Paste into Laufzeit and click **Sign in**:
   - **Epic**: the page's text (or only the value of `authorizationCode`)
   - **GOG**: the whole address of the almost empty page, containing `on_login_success?…code=…`
   - **Amazon**: the whole address of its homepage, containing `openid.oa2.authorization_code=…`

The code works once and only for a few minutes; if refused, open the login page again.

Laufzeit then loads your games and covers, again once a day, or with **Refresh library** (after buying).
**Disconnect** signs you out; installed games stay.

### Installing a game

Click **Install**. The dialog shows download and installed size, filled in:

| Field | Default |
| --- | --- |
| **Install folder** | `~/Games/Epic`, `~/Games/GOG` or `~/Games/Amazon`, later the last one used for that store. Each game gets its own folder. |
| **Prefix** | A new prefix for this game (recommended), in Laufzeit's data folder; or any of yours. |
| **Runner** | [Always your newest Proton](#always-the-newest-version). |
| **Language** (GOG) | Laufzeit's language if the game has it, else English; updates keep it. |
| **DLC** (GOG) | Your DLC is installed; untick to leave it out. |

The download runs in the background, with **Cancel** on the card. Installing again into the same folder
(the proposal) resumes. Games of one store install one after another; others show **Waiting**. The
dialog warns about too little space; a failed install shows why, with its log.

Afterwards it's an ordinary game: change prefix, runner, settings and artwork as usual. The cover is the
store's, unless you pick one with **Select artwork**.

### Updating and repairing

Laufzeit checks once a day; a game with a newer version says **Update**. Update it from its page or **⋮**
menu, or all under **Downloads** (**Look for updates** checks now). Nothing updates by itself; outdated
games still start, except some online games.

**Check and repair files** in the **⋮** menu downloads broken and missing files again (and updates an
Amazon game).

Both run like an install, with **Cancel**; the game can't start meanwhile. Finish a cancelled update
before you play: some files may already be new.

### Starting a store game

- **Epic**: the start asks Legendary for the command line, as online games need fresh tokens. Offline,
  games that can run offline still start. Your **launch arguments** go between the game's and the
  account's.
- **GOG**: no login needed. Starts what the game's `goggame-<id>.info` names. Installed in English; most
  games let you switch in their settings.
- **Amazon**: starts what `fuel.json` names, with the Amazon Games SDK's environment, so no Amazon
  Games app is needed.

On the first start, prerequisites (Visual C++, DirectX, …) are installed into the prefix, once per game;
the launch log shows what happened. For GOG they're GOG's shared redistributables, for Amazon the
`PostInstall` installers in `fuel.json`.

**Uninstall** removes an Epic or Amazon game through its tool, and a GOG game's folder (only if its
`goggame-<id>.info` is in it). A prefix inside that folder stays.

**Cloud saves** of Epic and GOG games can be synced, see [Save games](#save-games).

Not supported yet: Amazon cloud saves, picking single DLC, GOG's install scripts for some older games,
Galaxy features such as achievements, the language of Epic or Amazon games, and importing games another
launcher installed.

## Prefixes

A prefix is a self-contained Windows environment with its own `C:` drive, registry and programs.

### The prefixes page

**Prefixes** lists every prefix with its games (click one for its settings) or *Unused*. Prefixes in one
folder are grouped under it; hover for the full path.

- **Search** by game or path.
- **Filters**: *Unused*, *Shared by several games*, *Not set up yet* (Wine does that at the first start),
  *Folder missing* (e.g. drive not mounted), *Not readable* (no access, or no answer within a few
  seconds, like a dead network share). The rarer ones appear only when they match.
- **Sort** by game, path or number of games.
- **⋮** menu: **Install dependencies**, **Wine tools**, **Show folder**, **Remove**.

**Show in prefixes** on a game's page leads here. A removed prefix offers **Add it again**.

### Adding a prefix

Click **Add prefix** and choose a folder:

- **New or empty**: becomes a prefix; nothing is written until a game or tool runs.
- **Existing prefix** (with `drive_c`), from Lutris, Bottles, PortProton, Heroic or plain Wine: used as
  it is.
- **Steam's `compatdata/<appid>`**: Laufzeit uses the `pfx` folder inside.

A folder with other files is refused. In the game and install dialogs, prefixes are named after their
games (type a name to jump there), unused ones first, with the full path below.

### Installing dependencies (winetricks)

**Dependencies** lists common packages with explanations: Visual C++ 2005 to 2022, .NET Framework 4.8,
core fonts, DirectX shader compiler, D3DX9, XAudio/XACT, DirectShow, PhysX, GDI+, Visual Basic 6.
**Browse more packages** searches all of winetricks' DLL and font packages. Installed ones have a ✓.

Pick the runner (preselected if all the prefix's games share one) and click **Install**. The installers
come from their vendors and can take several minutes. A Proton runner with protonfixes (such as
Proton-GE) installs through umu-launcher, in the same Steam Runtime the game uses. Packages apply to every
game in the prefix.

### Wine tools

| Tool | Use it for |
| --- | --- |
| Wine configuration (`winecfg`) | Windows version, DLL overrides, graphics and drive settings |
| Registry editor (`regedit`) | Editing the registry |
| Command prompt (`cmd`) | A Windows command line |
| File explorer (`winefile`) | Browsing the virtual `C:` drive |
| Task manager (`taskmgr`) | Seeing and ending processes |
| Uninstall programs (`uninstaller`) | Removing programs |

### Removing a prefix

**Remove** (**⋮** menu) only takes it off the list: folder, programs and saves stay, and its games keep
working. Not while one of them runs.

## Runners

**Runners** lists the runners in the runners folder, Proton and Wine apart, with their games, search and
*in use* / *unused* filters.

### Downloading runners

**Download**, beside **Installed**, shows recent releases with date and size:

- **Proton-GE** (GloriousEggroll), the most used Proton for non-Steam games
- **Proton-CachyOS**, the plain x86_64 build
- **Wine (Kron4ek)**, staging WoW64: runs 32-bit games without a 32-bit Wine

Every download is checked against the release's checksum file before unpacking.

### Always the newest version

A game has one fixed version or **Always the newest** of its kind (a Proton-GE game stays on Proton-GE),
used from the next start after a download. Choose it on the game's page or settings; store games start
with it.

**All games to the newest version**, beside **Proton**, switches all Proton games. It lists their current
versions; untick to leave one. Games you chose a version for, and Wine games, never change.

> [!NOTE]
> Proton adapts a prefix to a newer version, so games sharing one change together. While one runs or has
> a chosen version, they stay. If a game has trouble, choose an older version.

### Deleting runners

**Delete** (**⋮** menu) works once no game uses the runner. For a symlink, only the link goes.

### umu-launcher

Proton starts through [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher). Laufzeit
keeps its own copy, downloaded at the first Proton start; the **umu-launcher** section shows the version
and offers updates. The Steam Linux Runtime it downloads (a few hundred MB) is shared with Lutris, Heroic
and other umu launchers.

### DXVK and VKD3D-Proton

Plain Wine lacks [DXVK](https://github.com/doitsujin/dxvk) (Direct3D 8 to 11 on Vulkan) and
[VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton) (Direct3D 12). Laufzeit downloads
them at the first Wine start and links them into the prefix on every launch. Proton brings its own.

The **DXVK / VKD3D-Proton** section shows versions, updates them, and can pin one; **Always the latest**
follows releases again. DXVK 3 needs a Vulkan 1.4 driver: on an older graphics card pick a 2.x such as
`v2.7.1`.

### GitHub token

GitHub allows 60 anonymous requests per hour for runner, umu and DXVK lookups. A
[personal access token](https://github.com/settings/tokens) without scopes, in the **GitHub** section on
the Runners page, raises that to 5000.

## Game settings

The pages under **Settings › Default for all games** (Performance, Graphics, Overlay, Proton) apply to
every game. In a game's dialog, any value can differ:

- A changed value is an override, highlighted and counted on the tab.
- Reset goes back to the global value.
- An override equal to the global value is dropped, so the game follows later changes.

### Performance

| Setting | Effect | Needs |
| --- | --- | --- |
| **GameMode** | Higher CPU governor and priority while the game runs | [GameMode](https://github.com/FeralInteractive/gamemode) |
| **Performance power profile** | *Performance* profile while the game runs, released even after a crash | power-profiles-daemon |
| **Prevent sleep** | System and screen stay awake | systemd-inhibit |

If a scheduler daemon is active (ananicy, ananicy-cpp, scx, scx_loader, falcond), GameMode would fight
it: Laufzeit uses the power profile instead and says so in the log.

The page also checks:

- **`vm.max_map_count`**: too low crashes some games (Easy Anti-Cheat titles, Baldur's Gate 3, Elden
  Ring, Diablo IV and others). 1048576 (current Fedora, Arch, Ubuntu, SteamOS) is enough. Below,
  **Increase now** sets Steam's value in `/etc/sysctl.d` (password via `pkexec`), or shows the command.
- **NTSync** (kernel 6.14+) can make games run smoother; newer Proton uses it by itself. If it isn't
  loaded, the page shows the command.

### Graphics

**Gamescope** runs the game in its own compositor: render width and height, FPS limit, fullscreen, **HDR**,
**variable refresh rate**, **keep the mouse in the game**, and **More options for Gamescope**. To
upscale, set a smaller render size and the monitor's as output, then choose **FSR 1** or **NIS** (with
sharpness), **linear**, **nearest neighbour**, **pixel** or **integer** (pixel art). The game must follow
the resolution it's told. Skipped without Gamescope or inside a Gamescope session (Steam's Game Mode).

**vkBasalt** adds **Sharpen (CAS)** and **Anti-aliasing (SMAA)**. Sharpening costs almost nothing and
helps below native resolution.

#### Frame generation

**Frame generation (MAKO FG)** adds in-between frames to almost any Vulkan or Direct3D 8 to 12 game. Install
[MAKO Renderer](https://github.com/eugeniosegala/MAKO) yourself; its free model needs no *Lossless
Scaling*. Set frames shown per real one (2 to 5) and the mode (*Quality* to *Extra performance*).
Without MAKO the game starts as usual, and the log says so.

- Prefer a game's own frame generation (FSR, DLSS, XeSS): it knows how things move.
- Best from about 60 real FPS; below, artifacts and lag show.
- MAKO turns off the Steam overlay and in-game HDR by default, and can't run vkBasalt with MangoHud
  (vkBasalt is then left out).
- Not in the Flatpak yet.
- MAKO FG by Eugenio Segala is free for non-commercial use
  ([CC BY-NC 4.0](https://creativecommons.org/licenses/by-nc/4.0/)).

#### Monitor and graphics card

**Monitor for games** (all games, for several monitors): Wine opens fullscreen games on the **Primary
monitor** (default). **Laufzeit's monitor** puts them where Laufzeit is:

- **KDE Plasma on Wayland:** Laufzeit adds a window rule to `~/.config/kwinrulesrc` while games run and
  removes it after. Without `kscreen-doctor` (Flatpak), a KWin script moves the window once it shows.
  Use monitors with the same
  resolution, as Wine still thinks it's on the primary one.
- **Elsewhere:** that monitor becomes primary for X11 programs while the game runs. Proton's Wayland
  driver ignores this, and Wayland panels don't move. On KDE Plasma, if Laufzeit's window is hidden (a
  start from the tray or command line), the active window's monitor counts.

**Graphics card for games** (all games) appears with more than one card. Games mostly pick the faster one
themselves; set it if yours don't. If the card is missing at a launch, the game starts without the setting
and its log says so.

### Overlay

[MangoHud](https://github.com/flightlessmango/MangoHud) shows FPS, frame times, load and temperatures in
the game. Start from a preset:

| Preset | Shows |
| --- | --- |
| **Minimal** | FPS in a corner |
| **Standard** | FPS, load and temperatures |
| **Detailed** | Everything, including driver and Wine version |
| **Competitive** | Large and bold, nothing else |

Then adjust values, position, color, opacity, corners and horizontal layout, with a preview. With
Gamescope, MangoHud runs as its overlay (`--mangoapp`) when available.

### Proton

The `PROTON_*` switches of the selected runner, read from its `proton` script. **Default** leaves it to
Proton and protonfixes; **On** and **Off** force it.

Common switches have a description, for example HDR, Wayland driver, WineD3D instead of DXVK, updating
DLSS, FSR 4 or XeSS, NVAPI, NTSync, Fsync, per-game shader cache, more memory for 32-bit games, SDL
controllers, PlayStation controller help, AMD's ML frame generation, and OptiScaler (swaps a game's
upscaler). The rest is under **Advanced**.

**FSR 4 model** (`FSR4_MODEL`) picks the variant, e.g. INT8 where FP8 is slow or broken. Needs Proton-GE
11-16 or Proton-CachyOS 11.0-20261203 or newer.

**protonfixes match** (UMU ID), in a game's **Proton** tab: umu applies the fixes for exactly that game.
Search by name (Steam matches need a SteamGridDB API key, the rest come from the
[umu database](https://github.com/Open-Wine-Components/umu-database)). One game can have entries per store
(GOG, Epic, …): pick yours. You can type an ID; `1091500` becomes `umu-1091500`.

## Artwork

With a free [SteamGridDB API key](https://www.steamgriddb.com/profile/preferences/api) on the
**SteamGridDB** page, **Select artwork** finds images:

| Kind | Used for |
| --- | --- |
| **Cover** | The library card and Steam's portrait cover |
| **Icon** | Shortcuts and Steam |
| **Wide cover**, **Hero**, **Logo** | Steam only: wide grid image, banner and logo on the game's page |

Search, pick the game, then an image per kind. Images are kept locally; **Remove** clears one. The match
is remembered.

## Steam integration

**Add to Steam** adds a non-Steam game with name, icon and artwork, also for Big Picture and Game Mode.
**Update in Steam** writes changes and keeps your collections and launch options. **Remove from Steam**
removes it, as does removing the game in Laufzeit.

Steam must be closed while its shortcuts change; Laufzeit asks to quit it and starts it again. The old
`shortcuts.vdf` is kept as `shortcuts.vdf.bak`.

Steam starts the game through Laufzeit (`--run <game-id>`), without a window, and shows it running as
long as it runs, even with Laufzeit open.

> [!NOTE]
> This needs the native Steam package: the Flatpak of Steam can't start programs outside its sandbox.

## Shortcuts

**To desktop** and **To start menu** create a launcher that starts the game directly
(`laufzeit --launch <game-id>`), with its SteamGridDB or `.exe` icon. Creating it again replaces it;
removing the game removes it.

## The tray icon

- **Show window** / **Hide window**
- **Quit "*game*" (force)** per running game, for a hung one
- **Quit**, which asks first while games run, since it ends them

Closing the window hides it to the tray. Without a tray (GNOME without AppIndicator), closing quits,
except while a game runs, when the window is minimized.

## Logs

Each launch logs everything the game and Wine/Proton print; the last 10 per game are kept, and 10 per
prefix for setup programs, winetricks and Wine tools. **Show log** opens the latest. Plain text files,
see [Configuration & files](configuration.md#data).

## Backup and restore

**Settings › Backup** puts games, prefix list, settings, categories, favorites, play times, covers and
icons into one `.tar.gz`.

> [!IMPORTANT]
> Not included: prefixes and game files (so [save games](#save-games) need their own backup), and store
> logins.

- **Create backup…** saves to a file of your choice. API keys and GitHub token only when you tick the box.
- **Restore from file…** shows the contents, asks, then replaces library and settings.
- **Automatic backups** (on for new installs; older setups keep their setting): weekly by default, when
  something changed, the newest four kept, folder configurable; **Back up automatically** turns them off.
  Laufzeit always backs up before a
  restore, so it (or an agent's change) can be undone with **Restore**. Each takes about as much space as
  covers and icons.

A restore keeps your API keys if the backup has none, this computer's runners folder and backup settings.
On another computer, prefixes and games need the same paths, and stores need connecting again.

### Save games

**Save games** on a game's page:

- **Back up now** saves them, with the game's settings, to Laufzeit's data folder.
- **Restore** puts a backup in place. Your current saves are backed up first (the last three of these are
  kept; your own backups stay until deleted).

Laufzeit backs up the prefix's whole user folder (*Documents*, *Saved Games*, *AppData*, without
caches):

- Games sharing a prefix share the backup; Laufzeit names them before a restore.
- Saves in the game's install folder aren't covered.
- Where *Documents* points to your own documents folder (some prefixes made elsewhere), it's left out.

#### Cloud saves

**Sync with Epic Games** or **GOG** compares saves before the game starts and after it ends; the newer
replace the older. Off until you turn it on per game; Laufzeit says when a game has no cloud saves.

- Changed on both sides, or different the first time: nothing is replaced; Laufzeit asks on the page and
  card.
- Your saves are backed up before the cloud's replace them; those outside the user folder go to
  `saves/<game-id>/replaced/` in the data folder.
- Offline, the game starts with local saves and Laufzeit says they weren't synced.
- No syncing while a download from that store runs.

A game removed and re-added under the same name gets its backups back. To back up or restore, the game
and others in its prefix must be closed.

## Language

English and German: **DE** / **EN** at the bottom of the sidebar, also for the tray menu. The first start
uses your system language. Below, the version number; click it for that version's changes on GitHub.
