---
description: >-
  What to do when a game doesn't start or Laufzeit misbehaves: common messages, logs, answers to questions and how to report a bug.
---

# Troubleshooting & FAQ

## A game doesn't start

1. **Read what Laufzeit says.** It names common causes and often offers the fix: **Install and start
   again** (missing runtime such as `MSVCP140.dll` or .NET) or **Use OpenGL and start again** (no working
   Vulkan driver). On another page, a message at the bottom right leads to the game.
2. **Read the log** (**Show log**): the last lines usually name the problem.
3. **Wait out the first launch.** It sets up the prefix, and with Proton downloads umu-launcher and the
   Steam Linux Runtime (a few hundred MB).
4. **Set the protonfixes match** (Proton): search for the game in its **Proton** tab.
5. **Try another runner:** newer or older Proton-GE, or plain Wine.
6. **Install missing dependencies.** `MSVCP140.dll`, `VCRUNTIME140.dll`, `d3dx9_43.dll`,
   `xinput1_3.dll` and the like in the log: **Dependencies** on the Prefixes page
   ([winetricks](user-guide.md#installing-dependencies-winetricks)).
7. **Check the Proton switches:** old DirectX 8/9 games with glitches, **OpenGL instead of DXVK
   (WineD3D)**; Nvidia detection crashes, **Disable NVAPI**.
8. **Look the game up on [ProtonDB](https://www.protondb.com/):** reports often name the runner,
   switches or launch arguments that work.

## Common messages

| Message | What to do |
| --- | --- |
| *Don't run Laufzeit as root* | Start it as your normal user: your session couldn't use a prefix created as root. |
| *Could not read the configuration* | `config.json` is damaged. Laufzeit left it untouched; fix the JSON or move the file away (see [Configuration file](configuration.md#configuration-file)). |
| *The game is already starting or running* | The game runs, possibly in a Laufzeit that Steam started. Use **Stop**, or end it from Steam. |
| *GitHub's rate limit for unauthenticated requests is exhausted* | Add a GitHub token on the Runners page (see [GitHub token](user-guide.md#github-token)) or wait an hour. |
| *… already contains files but doesn't look like a Wine or Proton prefix* | Laufzeit only adds empty folders or existing prefixes (with a `drive_c` inside). Choose an empty folder or the prefix folder itself. |
| *Steam is only installed as a Flatpak* | The Flatpak Steam can't start programs outside its sandbox. Install Steam from your distribution's packages to add games to Steam. |
| *Restart Steam?* | Steam must be closed while Laufzeit changes its shortcuts. Confirm to let Laufzeit quit and restart it (a running Steam game closes too), or quit Steam yourself first. |
| *vm.max_map_count too low* | Click **Increase now** on the Performance page, or run the command shown there. |
| *Python 3 wasn't found* | Legendary and gogdl (Epic, GOG) are Python programs. Install your distribution's `python3` package. |
| *The sign-in window shows an error or a captcha that won't go away* | Close it and use **Connect in the browser** instead. |
| *The sign-in didn't work* | The code works once, for a few minutes: **Open it again** and paste the new page (Epic) or address (GOG, Amazon). Amazon's address only works with a login started from **Connect in the browser** or **Open it again** in this Laufzeit. |
| *… isn't connected or the login has expired* | Connect the store again under **Stores**. Installed games stay; a game that can run offline starts without a login. |
| *… is still installing* | Disconnecting waits for the store's installs: cancel the install or let it finish first. |
| *The install failed: …* | **Show log** under the card has the store tool's full output. Not enough disk space is the most common cause. |

### Overlay, Gamescope or vkBasalt don't show up

A tool that isn't installed is left out at launch. Gamescope is also left out inside a Gamescope session
(Steam Deck's Game Mode).

### GameMode seems to have no effect

With a scheduler daemon such as ananicy or scx, Laufzeit uses the performance power profile instead. The
game's log says so.

## The app itself

### Clearing the browser data

Language and library view are remembered in the window's Chromium profile in
`~/.cache/com.tristan.laufzeit/cef/`, with its caches. To clear it, quit Laufzeit, then:

```bash
rm -rf ~/.cache/com.tristan.laufzeit/cef ~/.cache/com.tristan.laufzeit/cef-spare
```

Your library and settings are not stored there and stay.

### No tray icon

GNOME needs the
[AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/) for one.
Without it, closing the window quits Laufzeit, or only minimizes it while a game runs.

## FAQ

### Does it replace Steam's Proton?

No. For games you own on Steam, Steam's Proton is the simplest choice. Laufzeit is for everything else:
GOG, Epic, itch.io, EA, Ubisoft and Battle.net installers, standalone games and old CD games. You can still
add those to Steam through Laufzeit.

### Can I take my games over from Heroic or Lutris?

Yes, with prefixes and play times: **Add game** → **Import…**
([Importing from Heroic and Lutris](user-guide.md#importing-from-heroic-and-lutris)).

### Can I use my existing prefixes?

Yes, from Lutris, Bottles, Heroic or PortProton: add the folder under **Prefixes** and point the game at it.
Nothing is moved or converted.

### Proton or Wine?

Start with Proton-GE: it runs through umu in the Steam Linux Runtime, gets protonfixes, and most
compatibility reports refer to it. Use plain Wine for games or tools that misbehave under Proton, or when
you need a specific Wine version.

### Does Laufzeit work on the Steam Deck?

Yes. Use the AppImage or Flatpak in Desktop Mode, then add your games to Steam for Game Mode. Laufzeit
added as a non-Steam game opens in [Big Picture](user-guide.md#big-picture) there.

### Does Laufzeit send any data anywhere?

Only what its features need: release lookups and downloads from GitHub (runners, umu, DXVK, VKD3D-Proton,
winetricks), the update check on start and once a day (can be switched off), wine-mono from WineHQ, the umu database, Steam, GOG or Epic for game descriptions, ProtonDB,
AreWeAntiCheatYet, your stores once connected, and SteamGridDB, IGDB and RAWG with their API keys. No
telemetry.

### Where are my save games?

In the game's prefix, usually in `drive_c/users/steamuser/` (`Documents`, `AppData`, `Saved Games`).
Removing a game or prefix in Laufzeit never deletes them.

## Reporting a bug

[Open an issue](https://github.com/firsttris/laufzeit/issues) with:

- your distribution and GPU
- how you installed Laufzeit (Flatpak, AppImage, .deb, .rpm or from source) and its version
- the runner and the game
- for a game, the log from **Show log**
