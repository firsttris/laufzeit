---
description: >-
  How to use Laufzeit: library, stores, prefixes, runners, game settings, artwork, Steam, backups and save games.
---

# User guide

A tour of everything Laufzeit does. New to Laufzeit? Start with [Getting started](getting-started.md).

- [The library](#the-library)
- [Adding and editing games](#adding-and-editing-games)
- [Importing from Heroic and Lutris](#importing-from-heroic-and-lutris)
- [Installing a game from its setup program](#installing-a-game-from-its-setup-program)
- [Stores (Epic Games, GOG, Amazon)](#stores-epic-games-gog-amazon)
- [Prefixes](#prefixes)
- [Runners](#runners)
- [Game settings](#game-settings)
  - [Performance](#performance)
  - [Graphics](#graphics)
  - [Overlay](#overlay)
  - [Proton](#proton)
- [Artwork](#artwork)
- [Steam integration](#steam-integration)
- [Shortcuts](#shortcuts)
- [The tray icon](#the-tray-icon)
- [Logs](#logs)
- [Backup and restore](#backup-and-restore)
- [Language](#language)

## The library

The **Library** shows your games as cover cards (grid view) or as a compact list (list view);
switch with the two buttons at the right of the toolbar, and set the size of the cards with the
slider next to them. Search filters by name (`/` jumps to it). You can sort by name, by when you last
played, by when a game was added, by play time, or by runner. Laufzeit remembers the view, the sort,
the filters and the card size; the search stays until you clear it or close the window.

The library has up to three sections: **Continue playing** (the games you played last), **Installed**
and **In your stores** (the stores' games you haven't installed yet). A click on a section's title
folds it away.

### Favorites, categories and hidden games

The chips above the games pick what you see: **All**, **Favorites**, each of your categories, the
test results (once a game has one), and **Hidden** (once you've hidden a game). The numbers say how many games each holds.

- **Favorites**: the star on a card or row marks a game as a favorite.
- **Categories**: **Category** (with the plus) creates one, such as *Kinder* or *Koop*; the gear renames and
  deletes them. Add a game to categories on its page. An AI agent can sort a whole library into
  categories, see [Command line](cli.md#library-categories-and-favorites).
- **Hidden**: hide a game on its page, say a store's giveaway you won't play. It then only shows
  under **Hidden**.
- **Test status**: a small symbol at the top left of a cover says how the game ran when it was
  tested: ✓ works, ! works with issues, ✕ broken. Hover it for the note and the date. An AI agent
  sets it when it tests your games (see [Testing games on screen](cli.md#testing-games-on-screen)). Once the game's runner or program
  changes, the symbol fades: the result may no longer hold. Chips such as **✓ Works** show only
  the games with that result.

### The game's page

A click on a game's cover (or a right-click on a card or row) opens its page: its artwork, what it's
about with pictures and trailers, what it needs, and **Play** or **Install**. The boxes on the right
have the rest:

- **Info**: how Steam's users rate it and its Metacritic score, its tags, who made it, how it's
  played, and whether it supports a controller or HDR. If it asks for another account or has a copy
  protection such as Denuvo, that's there too. Ratings, tags and studios are links.
- **Compatibility**: how well it runs, see below.
- **Quick settings**: what's changed most, for this game only and from its next start: the runner,
  the FPS display, GameMode and Gamescope. *All settings* opens the rest, such as environment
  variables; see [Game settings](#game-settings).
- **Notes**: click the pencil to write; see [Notes](#notes).
- **Setup**: opens the game's folder and its prefix in the file manager. **Show in prefixes** leads
  to [the prefixes page](#the-prefixes-page).

**Library** at the top, `Esc` or the
mouse's back button lead back to where you were in the library.

For a game on Steam, the first pictures below the description are its trailers. A click plays one,
with sound.

**About the game** has the pictures and short clips its makers put between the texts on Steam. It
starts folded; **Show more** shows all of it. They load as you scroll to them, and the silent clips
play while you see them, unless your desktop is set to reduce animations.

The description, the pictures and what's in *Info* come from Steam's store, or, for a game Steam doesn't have, from GOG
or Epic if you have it there. For this, opening the page asks Steam (and GOG for a GOG game) about
the game by its number or name. Laufzeit sends nothing else with it, and the answer is kept for 30 days,
so Steam isn't asked again each time. A game that
none of them knows has its page without a description, unless one of these sources has it. A hero picture you picked under
[Artwork](#artwork) is shown instead of the store's.

**More sources.** Some games aren't on Steam, or not yet. On the **Game info** page you can enter free
keys for two game databases, in English only:

- **IGDB**, Twitch's database. It needs a Twitch account with two-factor authentication: register an
  application in the [developer console](https://dev.twitch.tv/console/apps) with `http://localhost` as
  the redirect URL and the client type *Confidential*, then enter its client ID and client secret.
  Trailers from here open on YouTube in your browser.
- **RAWG**, asked when IGDB doesn't have the game either. Get the key at
  [rawg.io/apidocs](https://rawg.io/apidocs).

They're only asked, by the game's name, about games that neither Steam nor GOG or Epic tells about, and
only a game of the same name counts. Laufzeit then looks again after 3 days, as Steam may have the game by then.

Two games can have the same name. If the page describes another game than yours, click **Wrong game?**
in the *Info* box and pick yours: each one Steam finds shows its picture, developer and release date.
You can also paste the link to its Steam page. The description, pictures and trailers are that
game's then, and so are the ProtonDB rating and the [protonfixes match](#proton), if one with a Steam
app ID was set. **None of these, not on Steam** takes Steam's description away.

How well it runs:

- **ProtonDB**: the game's rating on [ProtonDB](https://www.protondb.com), from Platinum to Borked,
  for a game whose UMU ID is a Steam app ID, or that you picked under **Wrong game?**.
- **umu fix**: umu-protonfixes has fixes for the game and applies them at launch.
- **Anti-cheat**: for an online game that has one, whether it lets the game run on Linux, from
  [AreWeAntiCheatYet](https://areweanticheatyet.com). Worth a look before you download it.

The ProtonDB rating also shows on the cards, and both in the list view, so you can see before installing a store game whether
it's likely to run. Play time is counted for every launch, also from Steam.

#### Notes

Anything worth remembering about a game: an offline login, why a setting is needed, where its config
file lives. The buttons above the text make headings, bold text, lists, lists to tick off and code;
next to it you see how it will look. It's Markdown, so you can type it too: `# Heading`, `**bold**`,
`- item`, `- [ ] to do`, `` `code` ``, `[text](https://…)`. A line ending in `:` is a heading as well.
`Ctrl+S` saves.

Notes are stored as plain text in `config.json`, so keep real passwords out.

### Statistics

**Statistics** in the sidebar shows how long you played: in total, in the last 7 days, on each of the
last 30 days, and which games most. Play time is counted by day since the version that brought this
page; what you played before is only in the totals.

### Updating Laufzeit

When there is a new version, a button for it appears at the bottom of the sidebar. It shows what's new
and, with *Update now*, downloads and installs it; *Restart Laufzeit* then starts the new version. The
version number below it opens the same window at any time, to look for an update by hand.

- The **AppImage** is replaced where it lies, under its old name, so shortcuts keep working. Its
  folder must be writable.
- The **`.deb`** and **`.rpm`** are installed by your package manager, which asks for your password.
- On an **image-based system** such as Fedora Silverblue, Kinoite or Bazzite, an installed `.rpm` can't
  update itself; use the AppImage or the Flatpak there.
- The **Flatpak** can't update itself: the button leads to the release, with the new bundle.

Every update is signed, and Laufzeit installs nothing whose signature doesn't match. It asks GitHub
for the newest version on start and once a day; switch that off in the same window.

### Keyboard and gamepad

- **Keyboard**: `/` goes to the search, the arrow keys move from cover to cover, Enter opens a game's
  page, and Esc goes back.
- **Gamepad**: the D-pad or the left stick moves, **A** presses, **B** goes back, and the shoulder
  buttons switch between the pages in the sidebar. Laufzeit only listens while its window has the
  focus, so it leaves a running game alone. Text needs a keyboard.

### Big Picture

**Big Picture** at the bottom of the sidebar turns Laufzeit into a view for the couch: it fills the
screen, with large covers in rows (*Continue playing*, your favorites, everything installed, and what
your stores still have for you) and the picture of the chosen game behind them. **A** opens a game's
page with everything on it, **B** goes back, and the shoulder buttons jump from row to row. *Desktop
view* at the top leads back. A game that didn't start is marked **Error**; its page says why.

It's the same library, not a second one. In the **Steam Deck's Game Mode**, and in any other Gamescope
session, Laufzeit starts in this view by itself: add Laufzeit to Steam as a non-Steam game to have it
there. To type something, such as in the search of the desktop view, open Steam's keyboard with
**Steam + X**.

### Downloads

**Downloads** in the sidebar lists the store installs that are running, with their speed and the
time left, and the ones that failed, to try again. The number next to it counts both. Below them
are the installs you cancelled: go on with one, or delete what it downloaded. **Updates** lists the
installed store games with a newer version; see [Updating and repairing](#updating-and-repairing).

Each game shows its SteamGridDB cover if you picked one, otherwise the icon from its `.exe`.

With a store connected (see [Stores](#stores-epic-games-gog-amazon)), the library also shows that store's
games you haven't installed yet, with an **Install** button instead of the play button, in the
**In your stores** section. Their covers are muted until you point at them. Chips above the library
then filter by source: all, your own, or one store. Store games carry the store's name on their
card.

| State | What you see |
| --- | --- |
| **Starting…** | The launch is being prepared. On first use this includes downloads and setting up the prefix, which can take a few minutes. A click on the button cancels it. |
| **Running** | The game's process runs. The play button turns into a stop button. |
| **Error** | The launch failed or the game exited with an error. The message and a **Show log** button appear below the game. |

**Stop** ends the game's whole session: its process tree, the umu container for a Proton game, and
the Wine session for a Wine game. Use it when a game hangs. It is the same as closing a game the
hard way, so unsaved progress is lost. Another game running in the same prefix goes on. A web page the game opened in your browser stays open.

A game whose launcher starts it and then closes itself counts as running until the game ends.

The **⋮** menu on a card (while you point at it) or in a list row has:

- **Show notes**: only for a game with notes; see [Notes](#notes).
- **Select artwork**: see [Artwork](#artwork).
- **Edit game**: the same dialog as when adding it.
- **Show in file manager**: opens the game's folder in your file manager, its `.exe` selected.
- **To desktop** / **To start menu**: see [Shortcuts](#shortcuts).
- **Add to Steam** / **Update in Steam** / **Remove from Steam**: see
  [Steam integration](#steam-integration).
- **Remove**: removes the game from the library together with its logs, artwork, shortcuts and
  settings files. The prefix and the game's files stay. A running game can't be removed.
- **Uninstall** (instead of **Remove**, for a game installed from a store): deletes the game's
  files as well. If they aren't there, because their drive isn't connected, say, Laufzeit asks
  whether to only remove the game from the library. It stays in your store library and can be installed again.

## Adding and editing games

**Add game** opens the game dialog. A new game only needs its **Program (.exe)**: it gets a prefix of its
own and follows the newest runner. **Prefix, runner and more settings** opens the rest, which is what
you see when editing a game. Once added, the game's page opens. The **General** tab holds what every
game needs:

| Field | Notes |
| --- | --- |
| **Name** | Filled in from the `.exe`'s file name (`BaldursGate3.exe` becomes *Baldurs Gate 3*). Change it freely. |
| **Program (.exe)** | The game's executable. Its embedded icon becomes the game's icon. |
| **Prefix** | Which prefix the game runs in. See [Prefixes](#prefixes). |
| **Runner** | Proton or Wine build to run it with. See [Runners](#runners). |
| **Environment variables** | `KEY=VALUE`, one per line. These win over every switch in the other tabs. `WINEDLLOVERRIDES` and `LD_PRELOAD` are added to what Laufzeit sets, not replaced. |
| **Launch arguments** | Passed to the game's `.exe`, for example `--launcher-skip -dx11`. Quote arguments with spaces: `-path "C:\My Game"`. |
| **Own commands** | **Start the game through** takes a program that starts the game itself, such as `obs-gamecapture`. **Before the game** and **After the game** are shell commands Laufzeit runs with the game's environment variables and waits for; their output is in the game's log. If one fails, the game starts all the same. |
| **Notes** (own tab) | Anything worth remembering about the game: an offline login, why a setting is needed, where its config file lives. They're on the game's page too, with buttons to format them; see [Notes](#notes). They're stored as plain text in `config.json`, so keep real passwords out. |

The other tabs (**Performance**, **Graphics**, **Overlay**, and **Proton** for a Proton runner)
override the global settings for this game only. See [Game settings](#game-settings).

## Importing from Heroic and Lutris

**Add game** → **Import…** lists the Windows games [Heroic](https://heroicgameslauncher.com/) and
[Lutris](https://lutris.net/) have installed, from their normal installs and their Flatpaks. Pick the
ones you want; an empty library offers it right on its page.

A game comes with its prefix, so its saves are there, its variables, arguments and DLL overrides, and
how long you've played it. It keeps the runner it had if Laufzeit has one of the same name, and gets
the newest Proton otherwise. Nothing is moved or changed: the game still works in the other launcher
too. Gamescope, wrapper scripts and the like aren't taken over; set those under **Settings**.

Laufzeit starts imported store games directly, without their store's login. Most don't mind. For one
that does, connect the account under **Stores** and install the game from there.

## Installing a game from its setup program

For games that come as an installer:

1. Click **Run setup file** in the library and choose the setup `.exe`, an `.msi` or a disc image
   (`.iso`). Or right-click it in your file manager → **Open With** → **Install Laufzeit**. Laufzeit
   opens the **Install with Laufzeit** dialog. If Laufzeit is already running, the existing window
   takes over.
2. Click **Run setup**. The game gets a new prefix and the newest runner unless you choose others
   (**+** creates a prefix in a folder of yours). The prefix is prepared first, exactly as for a game.
3. Go through the installer. While it runs, the dialog stays open.
4. When the installer exits, Laufzeit scans the prefix's desktop and start menu for shortcuts the
   installer created. Pick the one that starts the game, or choose the `.exe` yourself.
5. The game dialog opens with everything filled in. Check it and click **Add**. Closing the dialog
   before that asks first, since the game isn't in your library yet.

If no shortcut is found or setup failed, **Show setup log** shows what the installer printed.

From a terminal, or for an AI agent, [`laufzeit game install`](cli.md#installing-from-a-setup-file-or-a-disc)
does the same in one step. A disc image is mounted for the installation and unmounted after it; the
command line can also name another installer on the disc.

## Stores (Epic Games, GOG, Amazon)

Laufzeit can install and start the games of your **Epic Games Store**, **GOG** and **Amazon Games**
(Prime Gaming) accounts. They appear in the library next to the games you added yourself and run
with the same prefixes, runners and settings.

Laufzeit talks to each store through the command line tool the
[Heroic Games Launcher](https://heroicgameslauncher.com/) uses for it:
[Legendary](https://github.com/legendary-gl/legendary) for Epic and
[gogdl](https://github.com/Heroic-Games-Launcher/heroic-gogdl) for GOG and
[Nile](https://github.com/imLinguin/nile) for Amazon. A tool is downloaded when you connect its
store, at a version pinned in Laufzeit and checked against its SHA-256, and deleted again when you
disconnect. Like umu-launcher, Legendary and gogdl need **Python 3**, which almost every
distribution has installed; Nile brings its own.

### Connecting your account

Open **Settings › Stores** in the sidebar. There are two ways to sign in:

- **Connect** opens the store's login page in a window of Laufzeit's own. Sign in there; the window
  takes the code by itself, closes, and the store is connected. Nothing to copy. The window keeps no
  cookies, and the pages in it can't reach Laufzeit itself. Password managers built into your
  browser and "Sign in with Google" don't work in it, though (Google refuses embedded windows).
- **Connect in the browser** signs you in in your own browser, with your password manager and any
  sign-in option, and you copy the code back:

1. Click **Connect in the browser** next to the store. Your browser opens the store's login page.
   Sign in.
2. Bring the login back to Laufzeit and click **Sign in**:
   - **Epic** then shows a short page of text. Copy all of it (or only the value of
     `authorizationCode`).
   - **GOG** then shows an almost empty page whose address contains `on_login_success?…code=…`.
     Copy the whole address from the address bar.
   - **Amazon** then shows its homepage, with an address containing
     `openid.oa2.authorization_code=…`. Copy the whole address from the address bar.

   The code works once and only for a few minutes; if it's refused, open the login page again for
   a new one.

Either way, you sign in once: the store's tool renews the login by itself after that.

Laufzeit then loads your game list and the covers. It does so again once a day by itself; **Refresh library** loads it right away, for example
after you bought a game. **Disconnect** signs you out; the games you installed stay installed.

### Installing a game

Click **Install** on a game in the library. The dialog shows the download and installed size and
has everything filled in:

| Field | Default |
| --- | --- |
| **Install folder** | `~/Games/Epic`, `~/Games/GOG` or `~/Games/Amazon` on a store's first install, after that the folder you used last for that store. The game gets a folder of its own in it. |
| **Prefix** | A new prefix for this game alone (recommended), under Laufzeit's data folder. Any of your prefixes works too. |
| **Runner** | Always your newest Proton (see [Always the newest version](#always-the-newest-version)). |
| **Language** (GOG) | Laufzeit's own language if the game comes in it, otherwise English. Updates keep to it. |
| **DLC** (GOG) | The DLC you own is installed too; untick it to leave it out. |

The download runs in the background; the card shows its progress and has a **Cancel** button.
What was downloaded is kept, so installing again into the same folder, which the dialog proposes,
continues where it stopped. Games of one store
install one after another; the others show **Waiting** and start by themselves. The dialog warns
when the folder's drive has too little space. If an install fails, the card shows why, with the install's log.

Once installed, the game is an ordinary library game: you can change its prefix, runner,
settings and artwork in the game dialog. Its cover comes from the store; pick another one under
**Select artwork** if you like.

### Updating and repairing

Once a day, Laufzeit asks the stores whether your installed games have a newer version. One that does
says **Update** in the library. Update it from its page or its **⋮** menu, or all of them under
**Downloads**, where **Look for updates** asks right away. Nothing updates by itself, and an outdated
game still starts, except a few online games that insist on the newest version.

**Check and repair files** in the **⋮** menu compares every file of the game with the store's list and
downloads the broken and missing ones again. An Amazon game is updated along with it.

Both run like an install: under **Downloads**, one after another per store, and with **Cancel**. The game
doesn't start until it's done. Go on with a cancelled update before you play: part of the files may
be new already.

### Starting a store game

An **Epic** game's start asks Legendary for its command line first, because online games need
fresh login tokens on it. Without a connection, a game that can run offline still starts. A game's
**launch arguments** go between the game's own arguments and the account's, as in Epic's launcher.

A **GOG** game needs no login to start: Laufzeit starts the program the game's own
`goggame-<id>.info` names as its main one, with its arguments and working folder, just as GOG
Galaxy does. Games are installed in English; most let you switch the language in their settings.

An **Amazon** game starts with what its `fuel.json` names, in the working folder it asks for. Nile
adds the Amazon Games SDK's environment (the entitlement and product the game checks), so Prime
Gaming games that ask for it start without the Amazon Games app.

On its first start, a game installs what it lists as prerequisites (Visual C++ runtimes, DirectX
and the like) into its prefix. For GOG these are GOG's shared redistributables, downloaded once
into Laufzeit's data folder for all GOG games; for Amazon, the installers its `fuel.json` lists
under `PostInstall`. That runs once per game; the launch log shows what
happened.

**Uninstall** removes an Epic game through Legendary, an Amazon game through Nile (the files it
installed), and a GOG game's folder (only once it's certain to be the game's: its
`goggame-<id>.info` is in it). A prefix inside that folder stays.

**Cloud saves** of Epic and GOG games can be synced; see [Save games](#save-games).

Not supported yet: cloud saves of Amazon games, DLC picked one by
one (the DLC you own is installed with the game), GOG's install scripts for a few older games and
Galaxy features such as achievements, choosing the language of an Epic or Amazon game, and importing games installed by
another launcher.

## Prefixes

A prefix is a self-contained Windows environment: its own `C:` drive, registry and installed
programs, separate from your Linux system and from other prefixes.

### The prefixes page

The **Prefixes** page lists every prefix by the games that use it. A click on a game's name opens
its settings, and a prefix no game uses says *Unused*. Prefixes that sit in the same folder (say
`/mnt/games/Laufzeit/<game>/prefix` for each game) are grouped under that folder, shown once as a
heading, so each row only shows the part of the path that sets it apart. Hover over it for the
full path.

- **Search** finds a prefix by a game's name or by its path.
- **Filters** show only the prefixes that are *Unused*, *Shared by several games*, *Not set up
  yet* (Wine sets a prefix up the first time a game in it starts), *Folder missing* (nothing at
  its path, for example on a drive that isn't mounted) or *Not readable* (the folder can't be read,
  or didn't answer within a few seconds, like a network share whose server is gone). Each one
  shows how many prefixes it matches, and the rarer ones only appear when there are any.
- **Sort** by game, by path or by the number of games using each prefix. The folder headings
  follow the sort too.
- Each row's **⋮** menu has **Install dependencies** (winetricks, see below), **Wine tools**,
  **Show folder**, which opens the folder in your file manager, and **Remove**. In a wide window the
  first two also show on the row you point at.

**Show in prefixes** on a game's page opens this page at the game's prefix. If the prefix was
removed from the list, the page says so and offers to **Add it again**.

### Adding a prefix

Click **Add prefix** at the top, choose a folder and confirm:

- **A new or empty folder** becomes a new prefix. Nothing is written until the first game or tool
  runs in it.
- **An existing prefix** (a folder with a `drive_c` inside) is used as it is. That works for
  prefixes from Lutris, Bottles, PortProton, Heroic or plain Wine.
- **A Steam `compatdata/<appid>` folder** works too: Laufzeit uses the `pfx` folder inside it.

A folder that already contains other files is refused, so a prefix never ends up mixed into
unrelated data.

In the game dialog and the install dialogs, the prefix list names each prefix after its games, in
alphabetical order, so typing a game's name in the open list jumps to its prefix. Unused prefixes
come first, under their own heading. The chosen prefix's full path is shown below the list.

### Installing dependencies (winetricks)

**Dependencies** opens the winetricks dialog for a prefix. The common packages are
listed with a short explanation: the Visual C++ runtimes 2005 to 2022, .NET Framework 4.8, the
Windows core fonts, the DirectX shader compiler, D3DX9, XAudio/XACT, DirectShow, PhysX, GDI+ and the
Visual Basic 6 runtime. **Browse more packages** searches all of winetricks' DLL and font packages.
Packages already installed in the prefix are marked with ✓.

Pick the runner to install with (it's preselected when all of the prefix's games use the same one)
and click **Install**. Installing downloads the original installers from their vendors and can take
several minutes. A Proton runner that ships protonfixes (such as Proton-GE) installs through
umu-launcher, inside the same Steam Runtime the game later runs in.

The packages go into the prefix, so they apply to every game using it.

### Wine tools

**Wine tools** starts one of Wine's own programs in the prefix:

| Tool | Use it for |
| --- | --- |
| Wine configuration (`winecfg`) | Windows version, DLL overrides, graphics and drive settings |
| Registry editor (`regedit`) | Editing the prefix's registry directly |
| Command prompt (`cmd`) | A Windows command line in the prefix |
| File explorer (`winefile`) | Browsing the virtual `C:` drive |
| Task manager (`taskmgr`) | Seeing and ending Windows processes in the prefix |
| Uninstall programs (`uninstaller`) | Removing programs installed in the prefix |

### Removing a prefix

**Remove** (in a prefix's **⋮** menu) only takes a prefix off Laufzeit's list. The folder, its programs and save games stay on
disk, and games that use it keep working. A prefix whose game is running can't be removed.

## Runners

The **Runners** page lists the runners Laufzeit found in its runners folder, Proton and Wine apart,
each with the games using it. A search finds a runner by its name or a game's, and filters show only
the ones in use or unused.

### Downloading runners

**Download**, beside **Installed**, shows the recent releases of each source with date and size:

- **Proton-GE** (GloriousEggroll), the most widely used Proton build for non-Steam games
- **Proton-CachyOS**, the plain x86_64 build
- **Wine (Kron4ek)**, the staging WoW64 build, which runs 32-bit games without a separate 32-bit
  Wine

Every download is checked against the checksum file published with the release before it's
unpacked.

### Always the newest version

A game's runner is either one version or **Always the newest**: the newest one you have installed of
the same kind, so a game on Proton-GE stays with Proton-GE. Once you download a newer version, these
games use it from their next start. You choose it in the runner list of a game's page or its
settings; games you install from a store start out with it.

**All games to the newest version**, beside **Proton** on the Runners page, sets all your Proton
games to it at once. It lists the versions they have now: untick one to leave its games on it. Games
you chose a version for are never changed by it, and Wine games aren't either.

Proton adapts a prefix when it starts there with a newer version, so games that share a prefix
change together. While one of them is running, or has a version chosen for it, they stay on
theirs. If a game has trouble with a new version, choose an older one for it.

### Deleting runners

**Delete**, in a runner's **⋮** menu, works once no game uses it. A runner that is a symlink to another folder only
loses the link.

### umu-launcher

Proton runners start through [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher).
Laufzeit keeps its own copy, downloaded the first time a Proton game starts, and shows its version in
the **umu-launcher** section. When a newer release exists, the section offers the update.

The Steam Linux Runtime, which umu downloads on first use (a few hundred MB), is shared with Lutris,
Heroic and other umu-based launchers. If one of them already downloaded it, Laufzeit reuses it.

### DXVK and VKD3D-Proton

Plain Wine builds don't include [DXVK](https://github.com/doitsujin/dxvk) (Direct3D 8 to 11 on
Vulkan) or [VKD3D-Proton](https://github.com/HansKristian-Work/vkd3d-proton) (Direct3D 12 on
Vulkan). Laufzeit downloads each of them the first time a Wine game starts and links
them into the prefix on every launch. The **DXVK / VKD3D-Proton** section shows the versions in use
and updates both on request. Proton runners bring their own.

There you can also settle each of them on one version. DXVK 3 needs a driver with Vulkan 1.4; if
games stop starting on an older graphics card, pick a 2.x version such as `v2.7.1`. **Always the
latest** goes back to following new releases.

### GitHub token

Runner, umu and DXVK lookups use GitHub's API, which allows 60 anonymous requests per hour. If you
hit that limit, add a [personal access token](https://github.com/settings/tokens) (no scopes needed)
in the **GitHub** section on the Runners page. It raises the limit to 5000 requests per hour.

## Game settings

The four pages under **Settings › Default for all games** (Performance, Graphics, Overlay, Proton) set how every
game launches. Each game can override any of them in the matching tab of its game dialog:

- Changing a value in the game dialog makes it an override for that game, highlighted in the dialog.
  The tab shows how many overrides it has.
- The reset button next to an override goes back to the global setting.
- An override that ends up equal to the global setting is dropped, so the game follows future
  global changes again.

### Performance

| Setting | Effect | Needs |
| --- | --- | --- |
| **GameMode** | Raises CPU governor and process priority while the game runs | [GameMode](https://github.com/FeralInteractive/gamemode) |
| **Performance power profile** | Holds the *Performance* power profile for as long as the game runs, and releases it even if the game crashes | power-profiles-daemon |
| **Prevent sleep** | Keeps the system and screen from sleeping while the game runs | systemd-inhibit |

If a scheduler daemon that manages process priorities is active (ananicy, ananicy-cpp, scx,
scx_loader or falcond), GameMode would fight it over the same settings. Laufzeit then skips GameMode
and uses the performance power profile instead, and notes that in the game's log.

The page also checks `vm.max_map_count`. Some games and anti-cheat systems (Easy Anti-Cheat titles,
Baldur's Gate 3, Elden Ring, Diablo IV and others) crash when it's low. Values from 1048576, which
current Fedora, Arch, Ubuntu and SteamOS ship, count as enough. Below that, **Increase now** sets
Steam's value permanently through a `/etc/sysctl.d` file (with a password prompt via `pkexec`). If
`pkexec` isn't available, the page shows the command to run yourself.

At the bottom it says whether **NTSync** is ready: the Linux kernel (6.14 and newer) then does what
Windows games' threads need to wait for each other, which can make them run more smoothly. Newer
Proton versions use it by themselves. If the kernel has it but it isn't loaded, the page shows the
command for that.

### Graphics

**Gamescope** runs the game in its own nested compositor. You can set the width and height it renders
at, an FPS limit, and force fullscreen. To upscale a game, enter a smaller resolution as its width and
height and the monitor's as the output, and choose how the picture is scaled: **FSR 1** or **NIS**
(with adjustable sharpness), **linear**, **nearest neighbour**, **pixel**, or **integer** for pixel
art. This works for any game that follows the resolution it's told. It's skipped when Gamescope isn't installed or when Laufzeit
itself already runs inside a Gamescope session (as in Steam's Game Mode).
It can also do **HDR**, a **variable refresh rate**, and **keep the mouse in the game**. Whatever
else it can do goes into **More options for Gamescope**, as on its command line.

**vkBasalt** adds post-processing: **Sharpen (CAS)**, with adjustable strength, and **Anti-aliasing
(SMAA)**. Sharpening costs almost nothing and helps when rendering below native resolution.

**Frame generation (MAKO FG)** computes in-between frames for smoother motion in almost any Vulkan or
Direct3D 8 to 12 game. It uses [MAKO Renderer](https://github.com/eugeniosegala/MAKO), which you
install yourself, and its free model, so it doesn't need the paid *Lossless Scaling*. Set how many
frames are shown per real one (2 to 5) and the mode, from *Quality* to *Extra performance*. Without
MAKO Renderer, the game starts as usual, and its log says so.

- If a game has its own frame generation (FSR, DLSS, XeSS), prefer that: it knows how things move,
  while MAKO has to guess it from the finished picture.
- It works best from about 60 real FPS. Below that, artifacts and input lag show more.
- MAKO switches off the Steam overlay and HDR in the game by default, and can't run vkBasalt together
  with MangoHud; Laufzeit then leaves vkBasalt out.
- It isn't available in Laufzeit's Flatpak yet.
- MAKO FG by Eugenio Segala is free for non-commercial use
  ([CC BY-NC 4.0](https://creativecommons.org/licenses/by-nc/4.0/)).

**Monitor for games** is for setups with several monitors. Wine opens fullscreen games on the
**Primary monitor** (the default), wherever Laufzeit's window is. With **Laufzeit's monitor**, the game
starts on the monitor Laufzeit is on instead. On KDE Plasma with Wayland (KWin would reset a changed
primary monitor right away), Laufzeit adds a window rule while games run (in `~/.config/kwinrulesrc`,
taken out again when the last game exits), so KWin puts a game's windows on that monitor before they
show; while the game runs it stays there. Where the rule can't be added (no `kscreen-doctor`, as in
the Flatpak), a KWin script moves the windows there once they show, so they appear on the primary
monitor for a moment. As Wine still thinks the game is on the primary monitor, this is for monitors
with the same resolution.
Elsewhere, the monitor Laufzeit is on becomes the primary one for X11 programs (Xwayland included)
while the game runs, and the previous one comes back when it exits; Proton's Wayland driver ignores
that. A Wayland desktop's panels don't move. On KDE Plasma, when Laufzeit's window is hidden, e.g.
for a launch from the tray or the command line, the monitor with the active window counts. The
choice applies to all games.

**Graphics card for games** shows up when your computer has more than one, a laptop with an extra
NVIDIA or AMD card, for example. Games mostly pick the faster one by themselves; choose it here if
yours don't. It applies to all games. If the card isn't there at a launch, the game starts without
the setting and its log says so.

### Overlay

The [MangoHud](https://github.com/flightlessmango/MangoHud) overlay shows FPS, frame times, CPU and
GPU load, temperatures and more inside the game. Start from a preset:

| Preset | Shows |
| --- | --- |
| **Minimal** | Just the FPS, tucked into a corner |
| **Standard** | FPS, load and temperatures at a glance |
| **Detailed** | Every value, including status icons and technical info such as driver and Wine version |
| **Competitive** | Large and bold, nothing else |

Then adjust which values appear, the position, color, background opacity, rounded corners and a
horizontal layout. The preview shows the result. With Gamescope enabled, MangoHud runs as
Gamescope's own overlay (`--mangoapp`) when available.

### Proton

These are the switches Proton reads from the environment (`PROTON_*`). Laufzeit reads them from the
selected runner's own `proton` script, so you only see what that runner supports. Each switch has
three states: **Default** leaves the decision to Proton and protonfixes, **On** and **Off** force it.

The common switches have a description, for example HDR, the Wayland driver, WineD3D instead of
DXVK, updating DLSS, FSR 4 or XeSS, NVAPI, NTSync and Fsync, a per-game shader cache, more memory for
32-bit games, controllers via SDL, help for games that get along badly with PlayStation controllers, AMD's machine-learning frame generation, and OptiScaler, which
swaps a game's DLSS, FSR or XeSS for another upscaler. All other switches the runner understands are listed under
**Advanced**.

**FSR 4 model** picks the variant of FSR 4 that runs (`FSR4_MODEL`), for example INT8 where FP8 is slow
or shows errors. It takes Proton-GE 11-16 or Proton-CachyOS 11.0-20261203 or newer; older versions
ignore it.

In a game's **Proton** tab you also set its **protonfixes match** (the UMU ID). With the right ID,
umu applies the fixes known for exactly that game, and Proton its game-specific tweaks. Search by
name: Steam matches come from SteamGridDB (with an API key), the rest from the
[umu database](https://github.com/Open-Wine-Components/umu-database). Several entries for one game
belong to different stores (GOG, Epic, …); pick the store the game came from. You can also type an
ID, and a plain Steam app ID such as `1091500` becomes `umu-1091500`.

## Artwork

With a free [SteamGridDB API key](https://www.steamgriddb.com/profile/preferences/api), entered on
the **SteamGridDB** page, **Select artwork** finds images for a game:

| Kind | Used for |
| --- | --- |
| **Cover** | The card in Laufzeit's library, and the portrait cover in Steam |
| **Icon** | Desktop and menu shortcuts, and the icon in Steam |
| **Wide cover**, **Hero**, **Logo** | Steam only: the wide grid image, the banner on the game's page, and the logo on it |

Search for the game, pick the matching entry, then pick an image for each kind. Images are downloaded
once and kept locally. **Remove** clears one kind again. Laufzeit remembers the matched game, so the
next time the picker opens straight on its images.

## Steam integration

**Add to Steam** adds the game to Steam as a non-Steam game, with its name, icon and all chosen
artwork. It then appears in your Steam library, in Big Picture and in the Steam Deck's Game Mode.
**Update in Steam** writes changes (a new name, new artwork) to the same entry without touching what
you changed in Steam itself, such as collections or your own launch options. **Remove from Steam**
takes it out again, and removing a game from Laufzeit removes it from Steam as well.

When Steam starts the game, it runs Laufzeit with `--run <game-id>`: the game launches without
Laufzeit's window, and that Laufzeit exits with the game, so Steam shows the game as running exactly as
long as it is. This works even while Laufzeit is open, and the open window won't start the game a
second time.

Steam has to be closed while its shortcuts are changed, because a running Steam would overwrite
them. If it's running, Laufzeit asks whether to quit it; Steam is started again afterwards. Laufzeit
keeps the previous `shortcuts.vdf` as `shortcuts.vdf.bak`.

Laufzeit works with the native Steam package. The Flatpak version of Steam can't start programs
outside its sandbox, so it can't launch games through Laufzeit.

## Shortcuts

**To desktop** puts a launcher for the game on your desktop; **To start menu** adds it to your
desktop environment's application menu. Both start the game directly (through
`laufzeit --launch <game-id>`), opening Laufzeit if it isn't running yet. They use the game's
SteamGridDB icon if it has one, otherwise the icon from its `.exe`. Creating a shortcut again
replaces the old one, and removing the game removes its shortcuts.

## The tray icon

While Laufzeit runs, its tray icon offers:

- **Show window** / **Hide window**
- **Quit "*game*" (force)** for every running game, to end one that hangs
- **Quit**, which asks first if games are still running, since quitting ends them

Closing the window only hides it to the tray, so running games stay under Laufzeit's control. On a
desktop without a tray (GNOME without the AppIndicator extension), closing quits Laufzeit instead,
except while a game runs, when the window is minimized.

## Logs

Every game launch writes a log of everything the game and Wine/Proton print. Laufzeit keeps the last
10 per game. Setup programs, winetricks and Wine tools write logs per prefix, also the last 10. Open
the latest with **Show log** after an error. All logs are plain text files; see
[Configuration & files](configuration.md#data) for where they are.

## Backup and restore

**Settings › Backup** in the sidebar keeps your library safe: the games, the prefix list, every setting, your
categories, favorites and play times, and the covers and icons, in one `.tar.gz` file. The prefixes
and the games' own files stay where they are and aren't in it (save games live in the prefixes, so
back those up [per game](#save-games)), nor are your store logins.

- **Create backup…** saves one to a file you pick, to keep or to take to another computer. The
  API keys and the GitHub token only go in when you tick the box.
- **Restore from file…** replaces the library and all settings with a backup's. Laufzeit shows what's
  in it first and asks.
- **Automatic backups** are on in a new installation: Laufzeit backs up by itself, when it starts and while it runs, once
  the last backup is old enough (a week, or as you set it) and something changed since. The newest
  four are kept; you can change that and the folder they go to, or turn them off. If you've used
  Laufzeit since before this was the default, your setting stays as it was. Laufzeit
  always backs up right before a restore, even with automatic backups off. They're listed with
  **Restore**, so a restore, or a change an agent made, can be undone. Each takes about as much space
  as your covers and icons together.

A restore keeps your API keys when the backup has none, this computer's runners folder and its backup
settings. On
another computer, the prefixes and
games have to be at the same paths for the games to start, and the stores need connecting again.

### Save games

**Save games** on a game's page backs up its saves and puts them back:

- **Back up now** saves them, with the game's settings, to Laufzeit's data folder.
- **Restore** puts a backup in place of what's there. The saves from before are backed up first and
  show up in the list, so a restore can be undone. The last three of those are kept; your own backups
  stay until you delete them.

Windows games keep their saves in the user folder of the prefix (*Documents*, *Saved Games* and
*AppData*), and Laufzeit backs that up as a whole, without the caches. A few things follow from it:

- Games that share a prefix share the backup as well. Laufzeit names them before you restore one.
- A game that saves in its own install folder isn't covered.
- With some prefixes made outside of Laufzeit, *Documents* leads to your own documents folder. It's
  left out then.

**Sync with Epic Games** or **GOG**, for games from there, keeps the saves the same as the store's
cloud: they're compared before the game starts and after it ends, and the newer ones replace the
older. It's off until you turn it on for a game, and Laufzeit says so when the game has no cloud
saves. A few things to know:

- When the saves changed on both sides, or differ the first time, nothing is replaced. Laufzeit asks
  which to keep, on the game's page and its card.
- Before the cloud's saves replace yours, yours are backed up into the list above. Saves the game
  keeps outside of the prefix's user folder are copied to `saves/<game-id>/replaced/` in the data
  folder.
- Without a connection the game starts all the same, with the saves on this computer, and Laufzeit
  tells you that they weren't synced.
- While a download from the same store runs, there's no syncing.

If you remove a game and add it again under the same name, its backups are back too. The game, and any
other in its prefix, has to be closed for either.

## Language

Laufzeit is available in English and German. Switch with **DE** / **EN** at the bottom of the
sidebar; the tray menu follows. On first start, Laufzeit uses your system language.

Below the language switch, the sidebar shows Laufzeit's version. Click it to see what changed in that
version on GitHub.
