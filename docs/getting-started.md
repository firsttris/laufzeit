---
description: >-
  Install Laufzeit on Linux, add your first Windows game and start it with Proton. Also from a setup file, with what you need for the optional extras.
---

# Getting started

This guide takes you from a fresh install to a running game in a few minutes.

- [1. Install Laufzeit](#1-install-laufzeit)
- [2. Add your game](#2-add-your-game)
- [3. Start it](#3-start-it)
- [Installing a game from its setup program](#installing-a-game-from-its-setup-program)
- [Optional extras](#optional-extras)
- [Next steps](#next-steps)

## Key terms

| Term | Meaning |
| --- | --- |
| **Prefix** | A folder that holds a virtual Windows installation: its own `C:` drive, registry and installed programs. Each game runs inside one. Several games can share a prefix, or each can get its own. |
| **Runner** | The compatibility layer that runs Windows programs. Either **Proton** (Valve's Wine build used by Steam, and its community variants such as Proton-GE) or a plain **Wine** build. |
| **umu-launcher** | The tool Laufzeit launches Proton through. It runs Proton inside the Steam Linux Runtime, just as Steam does, and applies game-specific fixes (protonfixes). |

## 1. Install Laufzeit

Download a package from the [latest release](https://github.com/firsttris/laufzeit/releases/latest):

- **Flatpak** (any distribution with Flatpak, including immutable ones like Bazzite and SteamOS;
  releases after 0.1.10). It brings its own Chromium, and MangoHud and Gamescope come as Flathub
  extensions; Laufzeit shows the command when one is missing:

  ```bash
  flatpak install --user ./laufzeit_*_x86_64.flatpak
  flatpak run io.github.firsttris.Laufzeit
  ```

- **AppImage** (works on any distribution, including immutable ones like Bazzite and SteamOS):

  ```bash
  chmod +x laufzeit_*.AppImage
  ./laufzeit_*.AppImage
  ```

- **Debian, Ubuntu, Linux Mint, Pop!_OS**:

  ```bash
  sudo apt install ./laufzeit_*_amd64.deb
  ```

- **Fedora, openSUSE, Nobara**:

  ```bash
  sudo dnf install ./laufzeit-*.x86_64.rpm
  ```

Start Laufzeit as your normal user, not with `sudo`. A prefix created as root would be owned by
root, and your desktop session couldn't use it afterwards, so Laufzeit refuses to start as root.

## 2. Add your game

An empty library offers three ways to start. For a game whose files are on your computer already,
take **Add an installed game** (later: **Add game** at the top):

1. **Program (.exe)**: choose the game's executable. The name is filled in from the file name.
2. If no runner is installed yet, the dialog offers the newest **Proton-GE**: click **Download** and
   wait for it. Laufzeit verifies the download against the checksum the release publishes.
3. Click **Add**.

The game gets a prefix of its own in Laufzeit's data folder and always runs with the newest runner
you have. To choose another prefix or runner, open **Prefix, runner and more settings** in the
dialog. With a Proton runner, the **Proton** tab there offers a **protonfixes match**: search for your
game, so umu applies the fixes known for it. Without a match, only general fixes apply.

**Another runner:** the **Runners** page has more of them under **Download**:

| Source | Kind | Good for |
| --- | --- | --- |
| **Proton-GE** | Proton | The usual choice. It's Valve's Proton plus extra fixes and media codecs. |
| **Proton-CachyOS** | Proton | An alternative Proton build with CachyOS's patches. |
| **Wine (Kron4ek)** | Wine | Plain Wine (staging, WoW64), for games or apps that run better outside Proton. |

Laufzeit also picks up any Proton or Wine build placed in its runners folder, for example copied or
symlinked from Steam's `compatibilitytools.d`. See [Configuration & files](configuration.md#data) for
where that folder is.

**Games you have in Heroic or Lutris:** click **Import…** in the *Add game* dialog. See
[Importing from Heroic and Lutris](user-guide.md#importing-from-heroic-and-lutris).

**A prefix you already have**, for example from Lutris, Bottles, PortProton or Heroic, or a game's
`compatdata/<appid>` folder from Steam: add it under **Prefixes** → **Add prefix** first. Laufzeit uses
it as it is; for Steam's folders it picks the `pfx` folder inside automatically.

## 3. Start it

Click the play button on the game's card (or **Start** in the list view). The first launch of
a new prefix takes a while: Laufzeit downloads umu-launcher and the Steam Linux Runtime (a few
hundred MB, once) for Proton, or initializes the prefix and installs wine-mono and DXVK for Wine.
The card shows **Starting…** in the meantime and **Running** once the game is up.

If it fails, the card shows the error and a **Show log** button. The
[troubleshooting guide](troubleshooting.md) covers the common cases.

## Installing a game from its setup program

Many games come as an installer (`setup.exe`) rather than a ready-to-run folder:

1. Click **Run setup file** in the library and choose the installer (`.exe` or `.msi`) or a disc image
   (`.iso`). Or right-click it in your file manager → **Open With** → **Install Laufzeit**, an entry
   Laufzeit registers the first time it starts.
2. Click **Run setup** and go through the installer as on Windows. A new prefix and the newest
   runner are chosen already.
3. When the installer closes, Laufzeit looks for the shortcuts it created and offers them as the
   game to add. Pick the right one (or choose the `.exe` yourself) and add the game.

## Optional extras

These make the matching settings work. When a tool isn't installed, Laufzeit leaves its setting out
at launch instead of failing the game.

| Tool | Enables |
| --- | --- |
| [MangoHud](https://github.com/flightlessmango/MangoHud) | The in-game overlay with FPS, frame times and temperatures |
| [GameMode](https://github.com/FeralInteractive/gamemode) | CPU governor and priority tweaks while a game runs |
| power-profiles-daemon | Holding the *Performance* power profile while a game runs |
| [Gamescope](https://github.com/ValveSoftware/gamescope) | Running a game in its own compositor with a fixed resolution and FPS limit |
| [vkBasalt](https://github.com/DadSchoorse/vkBasalt) | Sharpening and anti-aliasing as post-processing |
| Steam | Importing Steam prefixes and adding games to Steam |
| A [SteamGridDB](https://www.steamgriddb.com/) API key | Cover art and other artwork |

Most gaming-focused distributions (Bazzite, Nobara, CachyOS, SteamOS) ship most of these already.

## Next steps

- Make games look good in your library with [artwork from SteamGridDB](user-guide.md#artwork).
- Tune performance and visuals [globally or per game](user-guide.md#game-settings).
- [Add your games to Steam](user-guide.md#steam-integration) to launch them from Big Picture or
  the Steam Deck's Game Mode.
