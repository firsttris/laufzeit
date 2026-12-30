---
description: >-
  Manage your Laufzeit library from a terminal or a script, and let an AI agent such as Claude Code add, fix and test your games.
---

# Command line & AI agents

Do what the window does from a terminal or a script, or let an AI agent such as
[Claude Code](https://claude.com/claude-code) [run your library](#working-with-an-ai-agent): you say what
you want, and you play.

## How it works

Call Laufzeit with a command instead of no arguments:

```bash
laufzeit game list
laufzeit prefix list
laufzeit runner list
laufzeit --help            # every command
laufzeit game add --help   # one command's options
```

With the AppImage, that's `./laufzeit_*.AppImage game list`. With the Flatpak, it's
`flatpak run io.github.firsttris.Laufzeit game list`; an alias saves typing it:

```bash
alias laufzeit='flatpak run io.github.firsttris.Laufzeit'
```

`laufzeit skill install` from the Flatpak writes that form into the skill, so an agent uses it from
the start.

The commands do what the matching buttons do, and an open window shows changes within a second.

> [!IMPORTANT]
> They need your desktop session, as any launch does: run them in a terminal on your desktop, not over SSH.

Name a game by its ID (the first 8 characters from `game list` are enough), its name, or a part only one
game has: `laufzeit game launch quake`.

## Games

| Command | Does |
| --- | --- |
| `game list` | Games with ID, runner, UMU ID and prefix |
| `game show <game>` | All settings of a game |
| `game add --exe <exe> --prefix <dir> --runner <id> [settings]` | Adds a game, creating an unknown prefix first. Without `--name`, the name comes from the `.exe` |
| `game install <installer> --prefix <dir> [--runner <id>] [--name] [--exe] [--setup] [settings] [-- <installer args>…]` | Runs a setup `.exe`, `.msi` or disc image (`.iso`) and adds the game it installed; see [below](#installing-from-a-setup-file-or-a-disc). Without `--runner`, the newest Proton |
| `game import [<game>…] [--all] [--from heroic\|lutris]` | Lists games installed by [Heroic and Lutris](user-guide.md#importing-from-heroic-and-lutris); with names or keys, or `--all`, adds them with prefixes, settings and play times |
| `game edit <game> [--name] [--exe] [--prefix] [--runner] [--clear-env] [settings]` | Changes a game; what you don't pass stays |
| `game saves backup <game>` | Backs up the game's [saves](user-guide.md#save-games) |
| `game saves list <game>` | Lists the backups of its saves, newest first |
| `game saves restore <game> <backup>` | Restores saves from a file or a number from `game saves list`; the current ones are backed up first |
| `game saves cloud <game> <on\|off>` | Sync an Epic or GOG game's saves with the store before and after each launch |
| `game saves sync <game> [--keep local\|cloud]` | Syncs now. If both sides changed, `--keep` must say which stays |
| `game remove <game> [--keep-files]` | Like **Remove** in the window, also from Steam if it isn't running; prefix and files stay. A store game needs `--keep-files`, else use `store uninstall` |
| `game launch <game>` | Starts the game, waits until it exits, prints the log's path |
| `game stop <game>` | Ends the game, even one the window or Steam started; others in the prefix go on |
| `game log <game> [--print]` | Path of the latest log; `--print` the log itself |
| `game artwork <game> [--query] [--steamgriddb-id] [--kinds cover,icon,wide,hero,logo]` | Best-rated SteamGridDB images (needs the API key) |
| `game shortcut <game> [--place menu\|desktop]` | Creates a start menu or desktop shortcut |
| `game steam-add <game> [--restart-steam]` / `game steam-remove <game>` | Adds the game to Steam, or removes it |

### Game settings

`game add`, `game install` and `game edit` take:

| Option | Sets |
| --- | --- |
| `--env KEY=VALUE` | An environment variable (repeatable). `--unset-env KEY` removes one |
| `--args "…"` | The launch arguments, quoted as on a Windows command line |
| `--wrapper "…"` | A program with its arguments to start the game through; `""` for none |
| `--before "…"`, `--after "…"` | A shell command to run before or after the game; `""` for none |
| `--notes "…"` | The game's notes, shown on its card; `""` removes them |
| `--umu-id <id>` | The [protonfixes match](user-guide.md#proton). A Steam app ID such as `377160` becomes `umu-377160`; `""` removes it. `--umu-store gog` sets the store |
| `--proton NAME=on\|off\|default` | A Proton switch for this game (repeatable), for example `--proton PROTON_USE_WINED3D=on` |
| `--gamemode`, `--power-profile`, `--inhibit-sleep`, `--mangohud` | `on`, `off`, or `default` to follow the global setting again |

For example, Fallout 4 with Proton-GE, its protonfixes, and the frame rate cap its physics need:

```bash
laufzeit game add --name "Fallout 4" \
  --exe "/games/Fallout 4/Fallout4.exe" \
  --prefix ~/Games/prefixes/fallout4 \
  --runner GE-Proton10-30 \
  --umu-id 377160 \
  --env DXVK_FRAME_RATE=58
```

### Installing from a setup file or a disc

`game install` is **Run setup file** in one step:

1. It adds the prefix if Laufzeit doesn't know it.
2. A disc image is mounted read-only with `udisksctl` (no root) and unmounted at the end. It runs the
   installer named in `autorun.inf`, else `setup.exe` or `install.exe`; `--setup <path on the disc>`
   picks another.
3. It waits until the installer and everything it started has ended.
4. It adds the game of the created shortcut, named after it unless `--name` is given.

```bash
laufzeit game install ~/Downloads/setup_game_1.0.exe --prefix ~/Games/prefixes/game \
  -- /VERYSILENT /SUPPRESSMSGBOXES /DIR="C:\Games\Game"
laufzeit game install ~/ISOs/GAME_DISC1.iso --prefix ~/Games/prefixes/game --umu-id umu-12345
```

Everything after `--` goes to the installer. Many can run without a window:

| Installer | Arguments |
| --- | --- |
| Inno Setup (GOG's offline installers, many others) | `/VERYSILENT /SUPPRESSMSGBOXES /DIR="C:\Games\<name>"` |
| NSIS | `/S`; folder with `'/D=C:\Games\<name>'` last (ignored for a folder with a space, as Wine quotes it) |
| Windows Installer (`.msi`) | `/qn` |

- An installer you have to click through opens its window; the command waits for you (or a
  [computer-use tool](#testing-games-on-screen)).
- No shortcut, or several (game and configuration tool): the command names them and stops. Use `game add`,
  or `--exe` next time.
- The installer's log is in the error and in the result's `log_path`.
- Ctrl+C or an agent's command timeout ends the installer and unmounts the image.
- Not covered: games that check for the disc while running, and installers asking for a second disc.
- Without `udisksctl` (package `udisks2`), extract the image, e.g. `7z x game.iso -ogame`, and pass the
  installer.

## Library, categories and favorites

`game` commands work on the library's games; `library` and `category` also cover uninstalled store
games. They name games by **key** (from `library list`: `epic:<app>`, `gog:<id>`, `amazon:<id>`, or the ID
of a game you added) or by name.

| Command | Does |
| --- | --- |
| `library list [--category <name>] [--favorites] [--hidden] [--tested works\|issues\|broken\|untested] [--compatibility]` | Every game with key, source, installed or not, categories, play time and test result. Hidden ones only with `--hidden`; `--tested` filters by result; `--compatibility` adds ProtonDB rating, umu-protonfixes match and anti-cheat support |
| `library favorite <game>… [--off]` | Marks or unmarks favorites |
| `library hide <game>… [--off]` | Hides games (under **Hidden**), or shows them |
| `library test-status <game> works\|issues\|broken\|clear [--note "…"]` | How an installed game ran: **works**, **issues** (black videos, no sound, needs a login) or **broken**, shown as ✓, ! or ✕ on the cover with the note as tooltip. `clear` removes it |
| `category list` | Categories and their number of games |
| `category add <name>` | Creates a category, e.g. `Kinder` |
| `category rename <category> <new name>` | Renames a category |
| `category remove <category>` | Deletes a category; its games stay |
| `category assign <category> <game>…` | Puts games in a category; a game can be in several |
| `category unassign <category> <game>…` | Takes games out of a category |

A store game keeps categories, favorite mark and play time across uninstall and reinstall. For sorting a
whole library with an agent, see [Organizing the library](#organizing-the-library).

## Stores

| Command | Does |
| --- | --- |
| `store list` | Epic Games, GOG, Amazon Games: connected, account, number of games |
| `store login <store>` | Opens the login page (`epic`, `gog` or `amazon`) |
| `store connect <store> <code>` | Finishes the login with the page's code and fetches the game list |
| `store disconnect <store>` | Signs out; installed games stay |
| `store sync <store>` | Fetches the game list again, e.g. after buying |
| `store install <game> [--dir <dir>] [--prefix <dir>] [--runner <id>] [--language <code>] [--without-dlc]` | Installs a store game. Defaults: the store's last folder, a new prefix, the newest Proton. GOG: `--language` (`de-DE`; else English), `--without-dlc` |
| `store update [<game>…] [--check]` | Updates the named games, or all with an update; `--check` only lists them |
| `store repair <game>` | Downloads broken and missing files again |
| `store uninstall <game>` | Deletes the files and removes it from the library; stays in the store list |

Games are named as in `library list`; a connected store's games all show there.

- **Logging in needs you:** `store login` opens the page and prints its address (open it yourself without a
  browser). Pass what the page shows to `store connect`, as with **Connect in the browser** (see
  [Connecting your account](user-guide.md#connecting-your-account)): Epic's page text, or the address for
  GOG and Amazon. The code works once, for a few minutes.
- **Long runs:** `store install`, `update` and `repair` print progress on stderr (every 10 % in a log);
  agents should run them in the background. Ctrl+C or a timeout stops the download, like **Cancel**.
  Meanwhile the game doesn't start. `store install` returns the new game (JSON with `--json`).
- **One install, update or repair per store** at a time, across window and command line.
- **The window** shows a command-line install in the library when done, not on **Downloads**; connect, sync
  and disconnect show after its next start or **Refresh library**.

## Prefixes

| Command | Does |
| --- | --- |
| `prefix list` | Prefixes, whether set up, and their games |
| `prefix add <dir>` | Adds a new or empty folder, or an existing prefix (also Steam `compatdata`) |
| `prefix remove <dir>` | Takes it off the list; the folder stays |
| `prefix winetricks <dir> [--runner <id>] <package>…` | Installs [winetricks](user-guide.md#installing-dependencies-winetricks) packages. Without packages, lists the installed ones |
| `prefix tool <dir> [--runner <id>] <tool>` | Opens `winecfg`, `regedit`, `cmd`, `winefile`, `taskmgr` or `uninstaller` |
| `prefix run <dir> [--runner <id>] <program> [args…]` | Runs a program and waits: an installer or a builtin such as `regedit /S settings.reg` |

Without `--runner`, a prefix command uses the runner all of the prefix's games use.

## Runners and umu-launcher

| Command | Does |
| --- | --- |
| `runner list` | Installed runners and their number of games |
| `runner sources` | Download sources (`proton-ge`, …) |
| `runner releases <source>` | Recent releases |
| `runner download <source> [<tag>]` | Downloads and verifies; without a tag the latest that isn't a pre-release or marked broken |
| `runner use-latest [--keep <id>]…` | Sets every Proton game to [always the newest version](user-guide.md#always-the-newest-version); games with a chosen runner, or on a `--keep` runner, stay |
| `runner remove <id>` | Deletes a runner no game uses |
| `umu status` / `umu install` | Shows or installs/updates umu-launcher |
| `umu search <name>` | Finds the UMU ID (protonfixes match) for a game |

`--runner latest` means the newest installed one: of the game's kind for `game edit`, the newest Proton for
`game add`, `game install` and `store install` (the default for the last two). Any other value fixes that
version.

## Backup and restore

| Command | Does |
| --- | --- |
| `backup create [<file>] [--with-secrets]` | Library, settings, categories, play times and artwork in one file (default `laufzeit-backup-<UTC date>-<time>.tar.gz` here). API keys only with `--with-secrets` |
| `backup list` | Automatic backups (and those before restores), newest first, numbered; not `backup create` files |
| `backup restore <file or number>` | A file or a number from `backup list`; the current state is backed up first, so `laufzeit backup restore 1` undoes it |

See [Backup and restore](user-guide.md#backup-and-restore) for what a backup holds.

## JSON output and exit codes

Add `--json` to any command for JSON on stdout: `laufzeit game list --json` (or `laufzeit --json game
list`). Messages for people go to stderr.

Exit codes: `0` success, `1` failure (error on stderr), `2` wrong arguments. `game launch` and
`prefix run` also exit `1` when the game or program fails.

## Working with an AI agent

Start the agent in a terminal on your desktop, tell it to use `laufzeit` (`laufzeit --help` lists
every command), and keep Laufzeit's window open to watch and try games.

### The Laufzeit skill

The [Agent Skill](https://docs.claude.com/en/docs/claude-code/skills), a `SKILL.md`, teaches an agent
the commands, `--json`, backing up first, one game at a time, logs, protonfixes, test results and notes.
It's used whenever you talk about your games.

| Command | Does |
| --- | --- |
| `skill install [--dir <dir>]` | Installs to `~/.claude/skills/laufzeit/`; `--dir` for agents that read skills elsewhere |
| `skill show` | Prints the skill, to read or paste into an agent |

```bash
laufzeit skill install
```

Run it again after updating Laufzeit, so it matches the new commands. Both work over SSH. The skill is also
in the repository: [`skills/laufzeit/SKILL.md`](https://github.com/firsttris/laufzeit/blob/main/skills/laufzeit/SKILL.md).

### What you can hand over

| Task | For example |
| --- | --- |
| **Set games up** | *"Add every game under `~/Games` to Laufzeit, with Proton-GE, one prefix per game, the right protonfixes match and artwork."* |
| **Install from a setup file or disc** | *"Install the game from `~/ISOs/GAME.iso` into its own prefix, then find its protonfixes match and artwork."* |
| **Install from your stores** | *"Connect my GOG account and install all my GOG games that are rated Gold or better on ProtonDB."* |
| **Move games over** | *"These games come with their own Wine and start scripts. Move each game out of its bundled prefix, add it to Laufzeit with Proton, and carry over the fixes from the scripts and my save games."* |
| **Fix games** | *"Fallout 4 crashes on start. Read its latest Laufzeit log and fix it."* |
| **Test games** | *"Add all games under `/mnt/games/` and check whether each one starts."* (needs a computer-use tool, see [Testing games on screen](#testing-games-on-screen)) |
| **Organize the library** | *"Create the categories Kids and Adults and sort all my games into them. Hide the store giveaways I've never played."* |
| **Tidy up** | *"Give every game without artwork a cover, and add my favorites to Steam."* |

### Organizing the library

The agent reads the whole library with `laufzeit library list --json`, creates the categories and sorts
games in by key:

```bash
laufzeit category add Kids
laufzeit category add Adults
laufzeit category assign Kids epic:Fortnite gog:1207658924
laufzeit category assign Adults "Fallout 4"
laufzeit library favorite "Fallout 4"
laufzeit library hide amazon:amzn1.adg.product.1234
```

It can look up age ratings, genres or co-op modes first. Categories appear as chips right away.

### Testing games on screen

The command line and log don't show what's on screen: a menu, a black window, an error dialog. A
**computer-use tool** for the Linux desktop (an MCP server with screenshots, mouse and keyboard) does, for
example:

- [Computer Use MCP Server](https://conare.ai/marketplace/mcp/computer-use): xdotool and scrot,
  X11 only.
- [codex-computer-use-linux](https://glama.ai/mcp/servers/maxionice/codex-computer-use-linux): a
  small set of tools, also on Wayland (through ydotool).

With one, the agent can test a whole library:

1. Start a game in the background: `laufzeit game launch <game> &` (it waits until the game exits).
2. Wait, take a screenshot and judge it: menu, launcher to click through, black screen, error.
3. Stop it with `laufzeit game stop <game>` and read `laufzeit game log <game> --print` if it looked
   wrong.
4. Fix the setup and try again.
5. Note the result: `laufzeit library test-status <game> works`, `issues --note "Videos stay
   black"` or `broken --note "Crashes on start with VK_ERROR_DEVICE_LOST; tried WINED3D"`.

A result belongs to the runner and exe tested. When either changes, it fades and `library list --tested
untested` lists the game again.

> [!WARNING]
> These community tools get full control of your desktop: check what one does before installing it, and
> stay near while the agent tests. Games needing an online login or a controller still need you.

### Setting games up

> [!IMPORTANT]
> Before larger changes, have the agent run `laufzeit backup create`; `laufzeit backup restore <file>`
> brings everything back.

1. **One game at a time.** The agent adds a game; you start it and say whether it works.
2. **Let it read the logs.** `laufzeit game log <game> --print` usually shows the fix.
3. **Protonfixes first.** With the right `--umu-id` (`laufzeit umu search <name>`), many games need
   nothing else.
4. **Carry over other launchers' settings:** environment variables (`DXVK_FRAME_RATE`,
   `WINEDLLOVERRIDES`, …), winetricks packages, registry keys. Generic ones (DXVK, d3dx9, esync, fsync)
   are in Proton already; game-specific ones become `--env`, `prefix winetricks` and
   `prefix run … regedit /S file.reg`.
5. **Write it down.** `--notes` keeps offline logins, why an override is set, where the resolution is.
6. **Saves live in the prefix.** Moving to a new prefix: `laufzeit game saves backup <game>` before, and
   after the game has started there, `laufzeit game saves restore <game> 1`.

The agent moves files with its own tools. Nothing in Laufzeit's commands deletes game files or prefixes,
except `store uninstall` (reinstallable from the store). Removing a game or prefix only takes it off the
lists.
