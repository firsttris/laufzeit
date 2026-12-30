---
description: >-
  Build Laufzeit from source, find your way around the code, and learn what CI checks, how releases work and how the Flatpak is built.
---

# Development

Build Laufzeit, find your way around the code, and see what CI checks.

## Building from source

A [Tauri](https://tauri.app/) app: Rust backend, [SvelteKit](https://svelte.dev/docs/kit) frontend (Svelte 5,
TypeScript). It uses Tauri 3 (alpha) with its Chromium (CEF) runtime (`tauri-runtime-cef`), not WebKitGTK,
whose renderer crashed on some colour emoji.

**You need:**

- Rust 1.89 or newer, via [rustup](https://rustup.rs/):

  ```bash
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

- [Bun](https://bun.sh/) as the package manager and script runner
- GTK 4.14 or newer with its headers, CMake and git. On Debian/Ubuntu (24.04 or newer):

  ```bash
  sudo apt install libgtk-4-dev libpulse0 libasound2-plugins build-essential cmake curl file git librsvg2-dev patchelf
  ```

  On Fedora: `sudo dnf install gtk4-devel pulseaudio-libs alsa-plugins-pulseaudio cmake gcc-c++ librsvg2-devel patchelf`.

- The first build downloads Chromium (CEF, about 1 GB unpacked) into the build folder; set `CEF_PATH` to
  share one copy between checkouts.
- `bun run tauri` also builds a patched Tauri CLI once ([`patches/README.md`](../patches/README.md)).

**Then:**

```bash
bun install
bun run tauri dev     # development build with hot reload
bun run tauri build   # release binary and bundles
```

The binary is `src-tauri/target/release/laufzeit`, the bundles are in `src-tauri/target/release/bundle/`.
`cargo build --release` doesn't embed the frontend.

**Recommended editor setup:** [VS Code](https://code.visualstudio.com/) with the
[Svelte](https://marketplace.visualstudio.com/items?itemName=svelte.svelte-vscode),
[Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) and
[rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) extensions.

## Everyday commands

| Command | Does |
| --- | --- |
| `bun run tauri dev` | Runs the app with the Vite dev server and hot reload |
| `bun run check` | Compiles the texts, type-checks the frontend (svelte-check) |
| `bun run lint` | Biome (format check and lints), then the [shared checks](#shared-checks) |
| `bun run checks` | Only the shared checks |
| `bun run format` | Formats the frontend with Biome |
| `bun run test` | Frontend tests (Vitest) |
| `bun run screenshots` | [Screenshots](#screenshots) from a demo library |
| `cargo test` | Backend and [end-to-end tests](#end-to-end-tests); regenerates `src/lib/bindings` |
| `cargo llvm-cov --summary-only` | Test coverage (needs [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)) |
| `cargo clippy --all-targets -- -D warnings` | Backend lints, as CI runs them |
| `cargo fmt` | Formats the backend |

Run `cargo` in `src-tauri/`, or add
`--manifest-path src-tauri/Cargo.toml`.

## Project layout

```text
messages/               UI texts, de.json and en.json (Paraglide JS)
src/
  routes/               The single page: sidebar, views and dialogs
  app.css               The design: colors, type and every shared control (buttons, fields,
                        dropdowns, chips, switches, badges, cards)
  lib/
    components/         Svelte components (GameCard, GameForm, Modal, Menu, …)
    stores/             One module per backend area: Svelte stores plus the invoke() calls
    bindings/           TypeScript types generated from Rust (don't edit)
    i18n/               Locale switching and backendError()
    types.ts            Re-exports the generated types
tests/                  Vitest tests
skills/laufzeit/         The Agent Skill (SKILL.md) built into `laufzeit skill install`
src-tauri/
  src/
    lib.rs              App setup, single-instance handoff, command registration
    cli.rs              The command line (`laufzeit game …`), with its tests in cli/tests.rs;
                        library, store, backup and skill commands in cli/<name>.rs
    commands/           One module per area, each with its tests in commands/<name>/tests.rs
    config.rs           Loading, migrating and atomically saving config.json
    models.rs           The persisted data model (games, settings)
    error.rs            AppError, the structured error every command returns
    tray.rs, locale.rs  Tray menu, and the texts Rust renders itself
    browser_profile.rs  Which Chromium profile a process uses: one each
  tests/                End-to-end tests of the program itself
  tauri.conf.json       Window, CSP, asset protocol scope, bundling
.cargo/config.toml      Where ts-rs writes the TypeScript bindings
```

### Backend modules

| Module | Responsibility |
| --- | --- |
| `backup` | Backups and restoring them, the automatic backups and their settings |
| `games` | The library, launching and stopping games, installers, shortcuts, the `--run` headless mode. `games/plan.rs` works out a launch's command and variables without starting anything |
| `prefixes` | The prefix list, and finding the real prefix inside a Steam compatdata folder |
| `runners` | Detecting runners and building the commands that run them |
| `runner_downloads` | Listing, downloading, verifying and unpacking runner releases |
| `umu`, `umu_database` | The managed umu-launcher copy, and the protonfixes (UMU ID) search |
| `graphics_layers` | DXVK, VKD3D-Proton and wine-mono for Wine runners |
| `winetricks`, `wine_tools` | Installing dependencies, and Wine's own tools |
| `performance`, `graphics`, `mangohud`, `proton_options` | The settings categories, and the config files and environment they turn into |
| `game_info`, `steam_match` | What a game is about for its page, and which game on Steam it is |
| `game_sources`, `igdb`, `rawg` | Where that comes from when neither Steam nor the game's store tells |
| `steamgriddb` | Artwork search, download and cache |
| `stores` (`epic`, `gog`, `amazon`, `helpers`) | Store accounts: the pinned store tools, the library cache and covers, installs, and the command line a store game starts with |
| `steam`, `binary_vdf` | Adding games to Steam through its binary `shortcuts.vdf` |
| `icons`, `shell_link`, `logs` | Exe icons, reading `.lnk` shortcuts, and log rotation |
| `github`, `locale` | The GitHub token, and the UI language as Rust needs it |

## Architecture

### Commands and state

The frontend calls Tauri commands (`invoke()` in `src/lib/stores/*`). The config is one `Mutex<AppConfig>`,
taken with `LockExt::locked()` (accepts a poisoned lock) and never held across an `.await`. Changes are saved
to `config.json` atomically.

### Command line

[clap](https://docs.rs/clap) in `cli.rs` parses `laufzeit game …`, `library …`, `prefix …`, `store …` and the
rest. They start the app without a window (like `--run`; `skill` needs no app) and call the frontend's
command functions, passing `app.state()`; progress comes from the same events.

- New command: add a variant to the subcommand enum and call the existing command function.
- A command an agent uses changed: update `skills/laufzeit/SKILL.md` (a test parses its examples).
- The window watches `config.json` (`watch_config_file`), reloads on outside changes and sends
  `config-changed`. An open form saves only what was changed in it (`mergeChanges`, `SettingsDraft`).

### Errors and events

Commands return `AppError` as `{ code, ...fields }`; `backendError()` turns it into text, so it follows the
language. `AppError::Other` stays untranslated.

Long-running work sends events: `game-initializing`, `game-started`, `game-exited`, `game-launch-error`,
`config-changed`, `runner-download-progress`, `runner-download-done`, and `pending-launch` and
`pending-install` when a second instance hands over arguments (`tauri_plugin_single_instance` in `lib.rs`).

### Launching

`prepare_prefix` readies a prefix alike for games, installers, winetricks and Wine tools. `run_game` builds
the wrapper chain ([What a launch sets up](configuration.md#what-a-launch-sets-up)), spawns it in its own
process group and tracks it in `RunningGames`. `LaunchingGames` claims it with a lock file in
`$XDG_RUNTIME_DIR`, so it never starts twice. Stopping ends the process tree, umu session and wineserver.

### Downloads

Runners are streamed, checked against the release's checksum file, extracted to a scratch folder and moved
into place. umu and the DirectX layers are swapped atomically (`replace_dir`).

### Security

- The Content Security Policy (`tauri.conf.json`) allows only the app's scripts, IPC, pictures from the app,
  asset protocol, SteamGridDB, Steam, GOG, IGDB, RAWG and YouTube (previews), and videos from Steam.
- The asset protocol is scoped to `artwork/` and `exe-icons/`.
- Commands that run something in a prefix only accept known prefixes; artwork only comes from SteamGridDB.

### Frontend

A single-page SvelteKit app (`adapter-static`) with runes. Shared: `Modal` (focus, Escape), `Menu`
(keyboard), `Message` (markup in a placeholder), `loadAll` (load errors), `Boundary` (contains drawing
errors).

## Texts and languages

Texts are in `messages/de.json` and `messages/en.json`, compiled by
[Paraglide JS](https://inlang.com/m/gerre34r/library-inlang-paraglideJs) into `src/lib/paraglide`
(`dev`, `build`, `check` and `test` do that themselves; `bun run i18n` does it alone).

- Components call `m.gameForm_tabCount({ count })`; by runtime ID: `pickMsg(msgGroup.wineTools_label, id)`.
- A sentence with markup stays one message with a placeholder:
  `<Message message={m.…} parts={{ name: snippet }} />`.
- Plurals are Paraglide variants.
- Backend errors are `backendErrors_<code>`; Rust's own texts (tray, dialogs) use the same files
  (`locale::text`).

`bun run test` checks keys, placeholders and unused messages; `cargo test` that every `AppError` has one.

To add a language, add `messages/<code>.json` with every key, list the code in
`project.inlang/settings.json`, extend the `Locale` types in `src/lib/i18n` and
`src-tauri/src/locale.rs`, and add it to the language switcher in `src/routes/+page.svelte`.

## Generated TypeScript types

[ts-rs](https://github.com/Aleph-Alpha/ts-rs) (dev-dependency) writes types marked
`#[cfg_attr(test, derive(ts_rs::TS), ts(export))]` to `src/lib/bindings/<Type>.ts` on `cargo test`;
`src/lib/types.ts` re-exports them. After changing one, run `cargo test` and commit the bindings, or CI fails.

## Tests and CI

- **Backend:** unit tests in `src-tauri/src/commands/<name>/tests.rs`. Don't change the process environment:
  take an `Env` and pass `env::fake(...)`. Temporary folders are `TestDir`s.
- **Frontend:** Vitest in `tests/`: pure helpers, games store (mocked Tauri), message files.

### End-to-end tests

`src-tauri/tests/play_a_game.rs` runs the real program with its own home and a shell script as Wine: add,
start and stop a game, and use the command line next to the window.

- Install `xvfb` so it doesn't touch your desktop; without `xvfb-run` it uses your X display.
- Ubuntu 24.04+: AppArmor blocks Chromium's sandbox for programs in `target/`. Allow until restart:

```bash
sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0
```

### Shared checks

`bun run checks` (part of `bun run lint`) runs the checks of
[firsttris/workflows](https://github.com/firsttris/workflows#checks), cloned by `scripts/checks.ts` into
`.cache/workflows` (delete to update). Settings: `checks.json`.

- **`file-size`:** max. 400 lines per file (TypeScript, Svelte, CSS, Rust; not tests).
- **`let`:** none in TypeScript and JavaScript; use `const` or a function, or put `// let: <reason>` above.
  Svelte components are exempt.
- **`cycles`:** no import rings between folders of `src/lib` and `src/routes` (`noImportCycles` covers single
  files; neither reads `.svelte`).
- **`i18n`:** every message in both languages and used, no UI text in TypeScript.

Old violations are listed in `.checks/`; add none. `bun run checks file-size --clean` (or `let`) shortens
them.

On pull requests `bun run checks pr` adds hints that never fail: functions over 80 lines, grown listed files,
code without docs, fixes without tests.

CI (`.github/workflows/ci.yml`) runs on every pull request to `main` that isn't a draft:

1. `bun run check`
2. `bun run lint`, and on pull requests the hints of `bun run checks pr`
3. `bun run test`
4. `cargo fmt --check`
5. `cargo clippy --all-targets -- -D warnings`
6. `cargo test`, then a check that `src/lib/bindings` is up to date
7. `bun run build` and `cargo build --release`

CI uses the latest stable Rust, so a new Clippy lint can fail a pull request on its own.

### Screenshots

`bun run screenshots` takes `docs/screenshot-*.png` (README, Flatpak metainfo): `scripts/screenshots.mjs`
serves `build/` in headless Chromium ([Playwright](https://playwright.dev/)). A stand-in for Tauri's IPC
(`scripts/screenshots-demo.mjs`) answers from a made-up library; `scripts/screenshots-art.mjs` draws covers,
as real ones belong to their publishers. A command without demo data fails the run.

- First run: `bunx playwright install --only-shell chromium`.
- After a change to the look: *Actions → Screenshots → Run workflow*. It renders in the official Playwright
  image and commits what changed.
- The moving picture (`docs/demo.webp`): `bun run build && bun scripts/screenshots.mjs docs --demo` (needs
  `ffmpeg`).
- The share preview (`docs/social-preview.png`): after new screenshots, `bun scripts/hero/render.mjs`
  (layout: `scripts/hero/card.html`).

### Icon

All sizes come from `src-tauri/icons/icon.svg`:
`bunx tauri icon src-tauri/icons/icon.svg -o src-tauri/icons`, then delete `android/` and `ios/`. The website
uses `docs/assets/icon.svg`; `static/favicon.png` and `docs/assets/favicon.png` are 64 px renderings.

## Flatpak

`io.github.firsttris.Laufzeit`, on the GNOME 51 runtime; `release.yml` attaches
`laufzeit_<version>_x86_64.flatpak` to every release.

- Model for decisions: [Lutris](https://github.com/flathub/net.lutris.Lutris),
  [Heroic](https://github.com/flathub/com.heroicgameslauncher.hgl) and
  [Bottles](https://github.com/flathub/com.usebottles.bottles) on Flathub. Look there first.
- AppImage, `.deb` and `.rpm` must keep working: Flatpak-only behaviour goes behind `host_env::is_flatpak()`.

### Building it

```bash
flatpak run org.flatpak.Builder --user --install --force-clean --disable-rofiles-fuse \
  flatpak/build-dir flatpak/io.github.firsttris.Laufzeit.yml
```

(Or `flatpak-builder` where installed.) It builds offline, as Flathub requires:

- `flatpak/cargo-sources.json` (from `Cargo.lock`) and `flatpak/node-sources.json` (from `package-lock.json`,
  as `flatpak-node-generator` can't read `bun.lock`). `flatpak/lock-from-bun.py` keeps `package-lock.json` at
  bun's exact versions.
- After changing `bun.lock` or `Cargo.lock`, run `flatpak/update-sources.sh` (with
  [flatpak-builder-tools](https://github.com/flatpak/flatpak-builder-tools) in `FBT`) and commit; the
  `Flatpak` workflow checks it, and `renovate-pins.yml` does it on Renovate's branches.
- Renovate (`.github/renovate.json5`) opens pull requests for the GNOME runtime (manifests, CI image, this
  page), shared-modules, 7-Zip, cabextract, Bun, Tauri, Legendary, gogdl and Nile, each with what to check.
  unrar (rarlab.com) has no release feed: update it by hand.
- `flatpak/spike/io.github.firsttris.Laufzeit.yml` repackages a local `.deb`
  (`bun run tauri build --bundles deb` first): quicker for trying, not for releases.

Run: `flatpak run io.github.firsttris.Laufzeit`, CLI: `flatpak run io.github.firsttris.Laufzeit game list`.

### What works differently in the sandbox

- **Paths:** library and settings in `~/.var/app/io.github.firsttris.Laufzeit`; umu's runtime, app menu and
  Steam are the host's (`host_data_home`). An empty library points to a native one in
  `~/.config/com.tristan.laufzeit` and explains moving it with *Backup*.
- **Stopping games:** pressure-vessel runs below the Flatpak portal, so the `PPid` chain breaks. Games get
  `LAUFZEIT_GAME_ID`, and `stop_game_gracefully` ends marked processes: `umu-run wineboot -k` or
  `wineserver -k`, then SIGTERM, SIGKILL (hard kills left hung games and orphaned Wine services). Native
  builds do the same.
- **Other instances:** each `flatpak run` has its own PID namespace. The window owns the single-instance name
  (`--launch`, `--install`); the instance running a game owns `io.github.firsttris.Laufzeit.Game.g<id>`,
  whose `Stop` method `game stop` calls.
- **No host commands:** no `--talk-name=org.freedesktop.Flatpak`. Laufzeit asks you to close Steam and shows
  the `vm.max_map_count` `sysctl` command instead of `pkexec`. Users can add it with `flatpak override`.
- **Portals instead of tools:** Inhibit portal against sleep, UDisks2 for disc images. MangoHud and Gamescope
  are extensions (`org.freedesktop.Platform.VulkanLayer.<Name>//26.08`).
- **Desktop:** shortcuts and Steam run `flatpak run io.github.firsttris.Laufzeit`. The tray icon is in
  `$XDG_RUNTIME_DIR/app/<id>`, the same path on the host; the program name is the app ID, so the window
  matches the desktop file.

### Still open

- Flathub: a `<release>` entry in the metainfo per version, then the submission (screenshots:
  `bun run screenshots`).
- Not tested: GNOME, NVIDIA, the Steam Deck, GameMode with `gamemoded`, and Steam stopping a Laufzeit
  shortcut (ending the outer `flatpak run` doesn't reach Laufzeit inside).

## Releases

CI releases a tag `vX.Y.Z` with [firsttris/workflows](https://github.com/firsttris/workflows):

1. *Actions → Bump version → Run workflow*: patch, minor or major.
2. It raises the version in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`
   (and `Cargo.lock`), commits, tags and starts `release.yml`.
3. `release.yml` runs checks and tests (skipped if `main`'s CI passed), builds AppImage, `.deb` and `.rpm` on
   Ubuntu 24.04 (`packages.yml`, which starts AppImage and `.deb` once) and the Flatpak, signs, and attaches
   them to a GitHub release with `latest.json` (update button), `SHA256SUMS` and a
   [build attestation](https://docs.github.com/en/actions/concepts/security/artifact-attestations)
   (`gh attestation verify <file> -R firsttris/laufzeit`).

A release reads only `main`'s cache, so `packages.yml` also runs on `main` on `Cargo.lock` changes and twice a
week.

### Signing

Updates must be signed with the key whose public half is `PUBLIC_KEY` in
`src-tauri/src/commands/updates.rs`, for exactly the offered version and package (the file name counts: sign
under final names). Make it with `bun run tauri signer generate -w ~/.tauri/laufzeit.key` and set two
repository secrets, readable only by the signing job:

```bash
gh secret set TAURI_SIGNING_PRIVATE_KEY --repo firsttris/laufzeit < ~/.tauri/laufzeit.key
```

```bash
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo firsttris/laufzeit
```

Without them the release stops at *Sign*: set them, then *Re-run failed jobs*.
`scripts/release-manifest.ts` checks every signature before publishing.

> [!CAUTION]
> Keep a copy of the key: installs with the old public key can't update to packages signed with another.

### AppImage

It's published as `laufzeit_<version>_x86_64.AppImage` (up to 0.3.4 `…_amd64.AppImage`, up to 0.1.10
`…_amd64-ubuntu-compat.AppImage`). It bundles Chromium (CEF) and GTK 4 from Ubuntu 24.04, so it needs glibc
2.39 or newer.

It carries the Flatpak's metainfo as `usr/share/metainfo/laufzeit.appdata.xml` (the AppImage catalog
[appimage.github.io](https://appimage.github.io/) reads it): edit
`flatpak/io.github.firsttris.Laufzeit.metainfo.xml` for both. `scripts/appimage-metainfo.sh` adapts it.

## Documentation website

These pages are published at [firsttris.github.io/laufzeit](https://firsttris.github.io/laufzeit/),
built from `docs/` with [Astro Starlight](https://starlight.astro.build/) and
[`@speicherstadt/docs`](https://github.com/Speicherstadt/bausteine/tree/main/packages/docs).

- A new page needs a `description:` in its front matter and an entry in `website/src/nav.ts`.
- The start page and the overview exist in German too (`docs/de/`): change both in the same pull request.
- `.github/workflows/docs.yml` builds and checks every pull request that changes the docs, and
  publishes from `main`.

```bash
cd website
bun install
bun run dev                              # preview, reloads on every change
bun run build && bun run check:dist      # as CI does, with: bun run typecheck
```
