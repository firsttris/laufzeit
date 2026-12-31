---
description: >-
  Install Laufzeit on Linux, add your first Windows game and start it with Proton. Also from a setup file, with what you need for the optional extras.
---

# Getting started

From a fresh install to a running game in a few minutes.

## Key terms

| Term | Meaning |
| --- | --- |
| **Prefix** | A folder that holds a virtual Windows installation: its own `C:` drive, registry and programs. Each game runs inside one; games can share it. |
| **Runner** | What runs Windows programs: **Proton** (Valve's Wine build from Steam, and variants such as Proton-GE) or plain **Wine**. |
| **umu-launcher** | What Laufzeit starts Proton with: inside the Steam Linux Runtime, as Steam does, with game-specific fixes (protonfixes). |

## 1. Install Laufzeit

Download a package from the [latest release](https://github.com/firsttris/laufzeit/releases/latest):

- **Flatpak**, for any distribution with Flatpak, including immutable ones like Bazzite and SteamOS.
  It brings its own Chromium. MangoHud and Gamescope are Flathub extensions; Laufzeit shows the
  command when one is missing.

  ```bash
  flatpak install --user ./laufzeit_*_x86_64.flatpak
  flatpak run io.github.firsttris.Laufzeit
  ```

- **AppImage**, for any distribution, including immutable ones like Bazzite and SteamOS:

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

> [!WARNING]
> Start Laufzeit as your normal user, not with `sudo`: a prefix created as root couldn't be used by
> your desktop session. Laufzeit refuses to start as root.

## 2. Add your game

For a game that is already on your computer, take **Add an installed game** in the empty library
(later: **Add game** at the top):

1. **Program (.exe)**: choose the game's executable. The name is filled in from the file name.
2. No runner yet? The dialog offers the newest **Proton-GE**: click **Download** and wait. The
   download is checked against the release's checksum.
3. Click **Add**.

The game gets its own prefix in Laufzeit's data folder and always runs with your newest runner.

- **Other prefix or runner:** open **Prefix, runner and more settings** in the dialog.
- **Protonfixes:** with a Proton runner, the **Proton** tab there has **protonfixes match**: search
  for your game, so umu applies its known fixes. Without a match, only general fixes apply.
- **Games in Heroic or Lutris:** click **Import…** in the *Add game* dialog, see
  [Importing from Heroic and Lutris](user-guide.md#importing-from-heroic-and-lutris).
- **A prefix you already have** (from Lutris, Bottles, PortProton, Heroic, or a
  `compatdata/<appid>` folder from Steam): add it under **Prefixes** → **Add prefix** first.
  Laufzeit uses it as it is; for Steam's folders it picks the `pfx` folder inside.

### Other runners

The **Runners** page has more under **Download**:

| Source | Kind | Good for |
| --- | --- | --- |
| **Proton-GE** | Proton | The usual choice: Valve's Proton plus fixes and media codecs. |
| **Proton-CachyOS** | Proton | An alternative with CachyOS's patches. |
| **Wine (Kron4ek)** | Wine | Plain Wine (staging, WoW64), for games that run better outside Proton. |

Laufzeit also picks up any Proton or Wine build in its runners folder, for example copied or
symlinked from Steam's `compatibilitytools.d`. Where that folder is:
[Configuration & files](configuration.md#data).

## 3. Start it

Click the play button on the game's card (or **Start** in the list view). The first launch of a new
prefix takes a while: Proton downloads umu-launcher and the Steam Linux Runtime (a few hundred MB,
once), Wine sets up the prefix with wine-mono and DXVK. The card shows **Starting…**, then **Running**.

If it fails, the card shows the error and **Show log**. See
[Troubleshooting](troubleshooting.md).

## Installing a game from its setup program

Many games come as an installer (`setup.exe`):

1. Click **Run setup file** in the library and choose the installer (`.exe` or `.msi`) or a disc image
   (`.iso`). Or right-click it in your file manager → **Open With** → **Install Laufzeit**, an entry
   Laufzeit registers on its first start.
2. A new prefix and the newest runner are already chosen. Click **Run setup** and go through the
   installer as on Windows.
3. When it closes, pick the game from the shortcuts it created (or choose the `.exe` yourself) and
   add it.

## Optional extras

Without its tool, a setting is left out at launch; the game still starts.

| Tool | Enables |
| --- | --- |
| [MangoHud](https://github.com/flightlessmango/MangoHud) | The in-game overlay with FPS, frame times and temperatures |
| [GameMode](https://github.com/FeralInteractive/gamemode) | CPU governor and priority tweaks while a game runs |
| power-profiles-daemon | The *Performance* power profile while a game runs |
| [Gamescope](https://github.com/ValveSoftware/gamescope) | Its own compositor with a fixed resolution and FPS limit |
| [vkBasalt](https://github.com/DadSchoorse/vkBasalt) | Sharpening and anti-aliasing |
| Steam | Importing Steam prefixes and adding games to Steam |
| A [SteamGridDB](https://www.steamgriddb.com/) API key | Cover art and other artwork |

Gaming-focused distributions (Bazzite, Nobara, CachyOS, SteamOS) ship most of these.

## Next steps

- Add [artwork from SteamGridDB](user-guide.md#artwork).
- Tune performance and picture [globally or per game](user-guide.md#game-settings).
- [Add your games to Steam](user-guide.md#steam-integration), for Big Picture or the Steam Deck's
  Game Mode.
