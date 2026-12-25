# To do

What the review of 0.4.0 found, bundled into pull requests in the order they're worked through.
`[x]` done, `[ ]` open, `[-]` blocked or waiting for a decision, with what it needs.

## 1. Starting and stopping games

- [x] `laufzeit game stop` of a game that isn't running ends whatever else runs in its prefix
- [x] Stopping one game ends the others in the same prefix
- [x] Ctrl+C on `laufzeit game launch` leaves the game running on its own
- [x] Cancelling during a cloud sync leaves the store's tool running
- [x] The window's installer doesn't wait for a `setup.exe` that starts the real one
- [x] Shortcuts can point to another program's AppImage
- [x] Two processes can install umu at the same time

## 2. Store downloads

- [x] Amazon: a download cut off counts as finished, for installs, updates and repairs
- [x] Amazon: a repair without enough free space checks nothing and reports success
- [x] Epic: files that couldn't be written count as installed
- [x] Epic: without a connection the download retries forever and floods its log
- [x] GOG: one failed request stops the update check of all games; ask in parallel
- [x] GOG: without a valid login, installs and updates hang before they fail
- [x] Epic: DLC cut off, bought later or outdated is never installed
- [x] Expired logins and missing connections are mixed up
- [x] Amazon: uninstalling during another install can lose one of the two
- [x] GOG: prerequisites are forgotten when their download fails
- [x] Cancelling a tool that hangs does nothing
- [x] Requests for games GOG doesn't show, on every library refresh

## 3. Backend

- [x] A prefix on a dead network drive freezes the window
- [x] Saves in a `Documents` that links to the real one are missing from backups
- [x] Exporting to Steam again overwrites own launch options
- [x] An expired GitHub token breaks downloads that work without one; one module for GitHub releases
- [x] No automatic backup while Laufzeit stays in the tray
- [x] Installers' shortcuts aren't found in prefixes from elsewhere
- [x] A linked `config.json` is replaced by a file
- [x] `--json` into a closed pipe crashes
- [x] Migrations of old data run on every start

## 4. Window

- [x] The import says no runner is installed when there is one
- [x] Closing the setup dialog after the installer ran loses the result
- [x] "Install and start again" can run twice
- [x] A failed start is invisible in Big Picture and on other pages; it can't be dismissed
- [x] Game updates are only looked for once per start
- [x] The edit dialog overwrites changes made meanwhile
- [x] An error while drawing replaces the whole window
- [x] The "Hidden" filter disappears while it's selected
- [x] "Install with Laufzeit" opens on top of the import
- [x] Sort names by their numbers
- [x] Backup settings show values that weren't saved; settings can undo an outside restore
- [x] Failures of file dialogs and "Show folder" are silent
- [x] A game just added can be hidden by the search; the search is lost on other pages
- [x] Plural of the import, names for fields and progress bars, keyboard in the edit tabs, narrow window in German

## 5. Out of date

- [x] Legendary 0.21.1 from the original project
- [x] HDR is automatic in GE-Proton; describe its new override
- [x] vkBasalt in the Flatpak
- [x] Release candidates of Wine aren't recommended
- [x] Laufzeit's monitor with Proton's Wayland driver
- [x] FSR 4 also runs on RDNA 2 through OptiScaler
- [x] Dependencies (Chromium moves with Tauri's CEF runtime, which names its version; TypeScript 7 once svelte-check's support isn't experimental)

## 6. New

- [x] Anti-cheat status of a game, before it's installed
- [x] GOG: choose the language; choose DLC
- [x] Choose the graphics card
- [x] Gamescope: HDR, variable refresh rate, mouse capture, own arguments
- [x] The library refreshes by itself
- [x] Proton's controller and DLSS options
- [x] NTSync status
- [x] A wrapper command and scripts before and after a game

## Needs somebody

- [-] GOG achievements (comet), itch.io, native Linux games: large, to be decided one by one
- [-] Trying the stores with real accounts, and importing from real Heroic and Lutris installs
- [-] Frame generation (MAKO) in the Flatpak: needs a graphics card to try the layers together
- [-] Test on a Steam Deck, NVIDIA and GNOME: needs the hardware
- [-] Submit to Flathub: needs the maintainer's account
