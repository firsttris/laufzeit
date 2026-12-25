# Development

How to build Laufzeit, how the code is organized, and what CI checks before a change is merged.

- [Building from source](#building-from-source)
- [Everyday commands](#everyday-commands)
- [Project layout](#project-layout)
- [Architecture](#architecture)
- [Texts and languages](#texts-and-languages)
- [Generated TypeScript types](#generated-typescript-types)
- [Tests and CI](#tests-and-ci)
- [Releases](#releases)
- [Documentation website](#documentation-website)

## Building from source

Laufzeit is a [Tauri](https://tauri.app/) app: a Rust backend with a
[SvelteKit](https://svelte.dev/docs/kit) frontend (Svelte 5, TypeScript) rendered by Chromium.
It uses Tauri 3 (alpha) with its CEF runtime (`tauri-runtime-cef`) instead of WebKitGTK: WebKitGTK's
renderer aborted the whole window on some colour emoji (the COLRv1 fonts most distributions now
ship), for example while typing in the search.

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

The first build downloads Chromium (CEF, about 1 GB unpacked) into the build folder; set `CEF_PATH`
to a folder of your own to keep one copy for all checkouts. `bun run tauri` also builds a patched
Tauri CLI once (see `patches/README.md`): the published alpha can't make the Linux packages yet.

**Then:**

```bash
bun install
bun run tauri dev     # development build with hot reload
bun run tauri build   # release binary and bundles
```

`bun run tauri build` writes the binary to `src-tauri/target/release/laufzeit` and the AppImage,
`.deb` and `.rpm` to `src-tauri/target/release/bundle/`. Use it rather than
`cargo build --release`, which doesn't embed the frontend.

**Recommended editor setup:** [VS Code](https://code.visualstudio.com/) with the
[Svelte](https://marketplace.visualstudio.com/items?itemName=svelte.svelte-vscode),
[Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) and
[rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) extensions.

## Everyday commands

| Command | Does |
| --- | --- |
| `bun run tauri dev` | Runs the app with the Vite dev server and hot reload |
| `bun run check` | Compiles the texts, then type-checks the frontend with svelte-check |
| `bun run lint` | Biome (format check and lints), then the [shared checks](#shared-checks) |
| `bun run checks` | Only the shared checks |
| `bun run format` | Formats the frontend with Biome |
| `bun run test` | Frontend tests (Vitest) |
| `bun run screenshots` | Takes the screenshots in `docs/` from a demo library (see [Screenshots](#screenshots)) |
| `cargo test` | Backend tests, the [end-to-end tests](#end-to-end-tests) included; also regenerates `src/lib/bindings` |
| `cargo llvm-cov --summary-only` | Measures how much of the backend the tests reach (needs [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)) |
| `cargo clippy --all-targets -- -D warnings` | Backend lints, as CI runs them |
| `cargo fmt` | Formats the backend |

Run the `cargo` commands in `src-tauri/`, or from the repository root with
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

**Commands and state.** The frontend calls Rust through Tauri commands (`invoke()` in
`src/lib/stores/*`). The config lives in one `Mutex<AppConfig>`. Commands take it through
`LockExt::locked()`, which also accepts a poisoned lock, and never hold it across an `.await`.
Every change is saved to `config.json` with a write to a temporary file and a rename.

**Command line.** `laufzeit game …`, `library …`, `prefix …`, `store …` and the rest are parsed with
[clap](https://docs.rs/clap) in `cli.rs`. They start the app without a window, as `--run` does
(all but `skill`, which needs no app), and call the same Tauri command functions the frontend
invokes, passing `app.state()` for their `State` parameters, so there is no second implementation
to keep in sync. Progress comes from the same events the frontend listens to. To add a command, add
a variant to the matching subcommand enum and call the existing command function. When you add,
rename or change a command an agent uses, update `skills/laufzeit/SKILL.md` too: a test parses
every example command in it. The window's process watches `config.json` (`watch_config_file`):
when another process changed it, the config is reloaded and the frontend gets `config-changed` and
refreshes the library and the settings. A form or settings page open meanwhile saves only what was changed
in it (`mergeChanges`, `SettingsDraft`).

**Errors.** Every command returns `AppError`, serialized as `{ code, ...fields }`. The frontend turns
it into text with `backendError()`, so an error stays in the chosen language even after switching.
`AppError::Other` carries text that stays untranslated, for technical failures.

**Events.** Long-running work reports through events: `game-initializing`, `game-started`,
`game-exited` and `game-launch-error` for launches, `config-changed` when another process changed
`config.json`, `runner-download-progress` and
`runner-download-done` for downloads, and `pending-launch` and `pending-install` when a second
instance hands its arguments over (see `tauri_plugin_single_instance` in `lib.rs`). The handed-over
value waits in the backend until the frontend takes it, so it isn't lost before the page listens.

**Launching.** `prepare_prefix` readies a prefix the same way for a game, an installer, winetricks or
a Wine tool, so a fresh prefix ends up identical whichever comes first. `run_game` then builds the
wrapper chain (see [What a launch sets up](configuration.md#what-a-launch-sets-up)), spawns it in
its own process group, and tracks it in `RunningGames`. A game in progress is claimed in
`LaunchingGames`, which also holds a lock file in `$XDG_RUNTIME_DIR`, so a Laufzeit that Steam started
and the open window never start the same game twice. Stopping a game ends its process tree, the umu
session and the wineserver.

**Downloads.** Runners are streamed to disk, checked against the release's checksum file, extracted
on the blocking thread pool into a scratch folder and moved into place. umu and the DirectX layers
are swapped in with `replace_dir` (an atomic `renameat2` exchange), so a running launch never finds
them missing.

**Security.** The webview runs under a Content Security Policy (`tauri.conf.json`) that allows only
the app's own scripts, IPC, and pictures from the app, the asset protocol, SteamGridDB, Steam, GOG,
IGDB, RAWG and YouTube (previews only), and videos from Steam. Covers and
icons load through the asset protocol, scoped to `artwork/` and `exe-icons/`. Commands that run
something in a prefix only accept prefixes Laufzeit knows, and artwork downloads only come from
SteamGridDB.

**Frontend.** A single-page SvelteKit app (`adapter-static`) with Svelte 5 runes. Each backend area
has a store module in `src/lib/stores`. Shared pieces: `Modal` (focus handling, Escape), `Menu`
(keyboard navigation), `Message` (a message with markup in a placeholder), `loadAll` (showing load
errors instead of empty views), `Boundary` (an error while drawing a page or dialog stays in there).

## Texts and languages

All texts live in `messages/de.json` and `messages/en.json`, compiled by
[Paraglide JS](https://inlang.com/m/gerre34r/library-inlang-paraglideJs) into `src/lib/paraglide`
(`dev`, `build`, `check` and `test` do that themselves; `bun run i18n` does it alone).

- Components call messages directly: `m.gameForm_tabCount({ count })`. A message picked by an ID at
  runtime goes through `pickMsg(msgGroup.wineTools_label, id)`.
- A sentence with markup in it (a `<code>` path, a link) stays one message with a placeholder,
  rendered by `<Message message={m.…} parts={{ name: snippet }} />`, so translations can reorder it.
- Plurals are Paraglide variants in the message file, not a choice in the code.
- Backend errors render as `backendErrors_<code>` with the error's fields as placeholders. The few
  texts Rust shows itself (tray menu, native dialogs) come from the same files, built into the
  binary (`locale::text`).

`bun run test` checks that both languages have the same keys and placeholders, that every message
is used and every used key exists. `cargo test` checks that every `AppError` variant has its message.

To add a language, add `messages/<code>.json` with every key, list the code in
`project.inlang/settings.json`, extend the `Locale` types in `src/lib/i18n` and
`src-tauri/src/locale.rs`, and add it to the language switcher in `src/routes/+page.svelte`.

## Generated TypeScript types

The types the frontend receives and sends (games, settings, payloads, `AppError`, …) are generated
from the Rust types by [ts-rs](https://github.com/Aleph-Alpha/ts-rs). A type marked with
`#[cfg_attr(test, derive(ts_rs::TS), ts(export))]` is written to `src/lib/bindings/<Type>.ts` when
`cargo test` runs; `src/lib/types.ts` re-exports them. ts-rs is a dev-dependency only, so the app
doesn't carry it.

After changing such a type, run `cargo test` and commit the updated bindings. CI fails when they
differ from what the Rust types generate.

## Tests and CI

- **Backend:** each command module has unit tests in `src-tauri/src/commands/<name>/tests.rs`. Tests
  don't change the process environment: functions that read variables take an `Env`, and tests pass
  `env::fake(...)`. Temporary folders are `TestDir`s, removed when the test ends.
- **Frontend:** Vitest tests in `tests/` cover the pure helpers, the games store with a mocked Tauri
  API, and the message files.

### End-to-end tests

`src-tauri/tests/play_a_game.rs` runs the real program, with a home of its own and a shell script in
place of Wine: it adds a game, starts it, stops it, and uses the command line next to the open window.
Chromium needs a display for that, so install `xvfb` (the tests then never touch your desktop); without
`xvfb-run` they use your X display. On Ubuntu 24.04 and newer, Chromium's sandbox can't start in a
program from `target/` while AppArmor restricts user namespaces. Allow them until the next restart
with:

```bash
sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0
```

### Shared checks

`bun run checks` (part of `bun run lint`) runs the checks all projects share, from
[firsttris/workflows](https://github.com/firsttris/workflows#checks). `scripts/checks.ts` clones them
into `.cache/workflows` on the first run; delete that folder to get a newer version. The settings are in
`checks.json`:

- **`file-size`:** no file over 400 lines (TypeScript, Svelte, CSS and Rust, without tests).
- **`let`:** no `let` in TypeScript and JavaScript files. Extract a function that returns the value or
  use `const`; where a loop with a cursor reads clearer, put `// let: <reason>` on the line above.
  Svelte components are not read, since `$state` and `$props` need `let`.
- **`cycles`:** no ring of imports between the folders in `src/lib` and `src/routes`. Biome's
  `noImportCycles` does the same between single TypeScript files. Neither follows the imports inside
  `.svelte` files.
- **`i18n`:** every message in both languages and used, no interface text in the TypeScript code.

What was there before the checks is listed in `.checks/`. Nothing is added to these lists; after a
cleanup, `bun run checks file-size --clean` (or `let`) shortens them.

On pull requests, `bun run checks pr` also prints hints that never fail: a function that is new or grown
past 80 lines, a listed file that grew, code without docs, a fix without a test.

CI (`.github/workflows/ci.yml`) runs on every pull request to `main` that isn't a draft:

1. `bun run check`
2. `bun run lint`, and on pull requests the hints of `bun run checks pr`
3. `bun run test`
4. `cargo fmt --check`
5. `cargo clippy --all-targets -- -D warnings`
6. `cargo test`, then a check that `src/lib/bindings` is up to date
7. `bun run build` and `cargo build --release`

The system packages and Chromium (CEF) come from the Actions cache (`apt-install` from
[firsttris/workflows](https://github.com/firsttris/workflows)), because the Ubuntu mirror is
sometimes very slow.

CI uses the latest stable Rust, so a new Clippy lint can turn a pull request red even if nothing
else changed.

### Screenshots

The pictures in `docs/screenshot-*.png` (README, the Flatpak's metainfo) are taken by
`bun run screenshots`: it builds the frontend and runs `scripts/screenshots.mjs`, which serves
`build/` and opens it in a headless Chromium with [Playwright](https://playwright.dev/). There is no
Rust backend: a stand-in for Tauri's IPC (`scripts/screenshots-demo.mjs`) answers every command
from a made-up library, and `scripts/screenshots-art.mjs` draws the games' covers and pictures. Real
covers belong to their publishers, so they don't appear in the pictures. A command without an answer is logged and fails the run; add its demo data there.

The first run needs Playwright's browser: `bunx playwright install --only-shell chromium`. After a
change to the look, run *Actions → Screenshots → Run workflow*: it takes the pictures in the
official Playwright image, so fonts and rendering are the same every time, and commits the ones
that changed.

The README's and the website's moving picture (`docs/demo.webp`) comes from the same script:
`bun run build && bun scripts/screenshots.mjs docs --demo`, which needs `ffmpeg`. The preview shown when a
link to the website is shared (`docs/social-preview.png`) lays the screenshots next to the app's name
and claim. After new screenshots, draw it again with `bun scripts/hero/render.mjs`
(`scripts/hero/card.html` is the layout).

### Icon

`src-tauri/icons/icon.svg` is the app icon; every other size (PNG, `.ico`, `.icns`) is made from it with
`bunx tauri icon src-tauri/icons/icon.svg -o src-tauri/icons` (then delete the `android/` and `ios/`
folders it adds). The website uses the SVG itself (`docs/assets/icon.svg`), and `static/favicon.png`
and `docs/assets/favicon.png` are 64 px renderings of it.

## Flatpak

Laufzeit is also built as a Flatpak, `io.github.firsttris.Laufzeit`, on the GNOME 51 runtime.
`release.yml` attaches `laufzeit_<version>_x86_64.flatpak` to every release. The launchers already
on Flathub ([Lutris](https://github.com/flathub/net.lutris.Lutris),
[Heroic](https://github.com/flathub/com.heroicgameslauncher.hgl),
[Bottles](https://github.com/flathub/com.usebottles.bottles)) were the model for every decision
below; when something in the sandbox needs a new answer, look at how they solve it first. The native
builds (AppImage, `.deb`, `.rpm`) must keep working as before: Flatpak-only behaviour goes behind
`host_env::is_flatpak()`.

### Building it

```bash
flatpak run org.flatpak.Builder --user --install --force-clean --disable-rofiles-fuse \
  flatpak/build-dir flatpak/io.github.firsttris.Laufzeit.yml
```

(`flatpak-builder` instead of `flatpak run org.flatpak.Builder` where it's installed on the host.)
The manifest builds from the checkout without network access, as Flathub requires. That needs:

- `flatpak/cargo-sources.json` (from `Cargo.lock`) and `flatpak/node-sources.json` (from
  `package-lock.json`). `flatpak-node-generator` can't read `bun.lock`, so `package-lock.json` is
  kept with exactly bun's versions: `flatpak/lock-from-bun.py` fills in the download URLs and
  checksums from `bun.lock` and fails on any difference.
- After changing `bun.lock` or `Cargo.lock`, run `flatpak/update-sources.sh` (with
  [flatpak-builder-tools](https://github.com/flatpak/flatpak-builder-tools) in `FBT`) and commit the
  results. The `Flatpak` workflow checks that they match. On Renovate's branches
  `renovate-pins.yml` does this by itself.
- Renovate (`.github/renovate.json5`) opens the pull requests for a new GNOME runtime (manifests,
  CI image, this page), the shared-modules submodule, 7-Zip, cabextract, Bun and Tauri, and for a
  new Legendary, gogdl or Nile (their sha256 come from `renovate-pins.yml`); each lists what to
  check before merging. unrar (rarlab.com) has no release feed Renovate reads: update it by hand.
- `flatpak/spike/io.github.firsttris.Laufzeit.yml` repackages a local `.deb` instead
  (`bun run tauri build --bundles deb` first). It's quicker for trying a change, not for releases.

Running it: `flatpak run io.github.firsttris.Laufzeit`, and the CLI as
`flatpak run io.github.firsttris.Laufzeit game list`.

### What works differently in the sandbox

- **Paths:** the library and settings live in `~/.var/app/io.github.firsttris.Laufzeit`. umu's
  runtime, the app menu and Steam are the host's (`host_data_home`). With an empty library, the
  window points to a native library in `~/.config/com.tristan.laufzeit` and explains moving it over
  with *Backup*.
- **Stopping games:** pressure-vessel's container runs below the Flatpak portal, in the app's PID
  namespace, so the `PPid` chain from umu-run breaks. Every game gets `LAUFZEIT_GAME_ID` in its
  environment, and `stop_game_gracefully` ends its marked processes as Lutris does:
  `umu-run wineboot -k` or `wineserver -k`, then SIGTERM, then SIGKILL. The native build does the
  same wherever it can see the marked processes. Hard kills (`pkill -9`, `wineserver -k9`) left hung
  games and orphaned Wine services behind.
- **Other instances:** every `flatpak run` is its own PID namespace. The window owns the
  single-instance name below the app ID (`--launch`, `--install`), and whichever instance runs a
  game owns `io.github.firsttris.Laufzeit.Game.g<id>`, whose `Stop` method `game stop` calls.
- **No host commands:** the Flatpak doesn't get `--talk-name=org.freedesktop.Flatpak`. So Laufzeit
  asks the user to close Steam before changing its shortcuts, and shows the `sysctl` command for
  `vm.max_map_count` instead of running `pkexec`. A user can add the permission with
  `flatpak override`.
- **Portals and D-Bus instead of tools:** keeping the system awake goes through the Inhibit portal,
  mounting a disc image through UDisks2. MangoHud and Gamescope are Flathub extensions
  (`org.freedesktop.Platform.VulkanLayer.<Name>//26.08`); the settings show the install command
  when one is missing. vkBasalt has no 26.08 build on Flathub yet.
- **Desktop:** shortcuts and the Steam entry run `flatpak run io.github.firsttris.Laufzeit`. The tray
  icon goes to `$XDG_RUNTIME_DIR/app/<id>`, the one folder with the same path on the host, and the
  program name is the app ID, so the window matches the desktop file.

### Still open

- Flathub: a `<release>` entry in the metainfo per version, then the submission (screenshots come
  from `bun run screenshots`).
- Not tested yet: GNOME, NVIDIA, the Steam Deck, GameMode with `gamemoded`, and what Steam does when
  it stops a Laufzeit shortcut (ending the outer `flatpak run` doesn't reach Laufzeit inside).

## Releases

Releases are built by CI from a tag `vX.Y.Z`, with the shared workflows from
[firsttris/workflows](https://github.com/firsttris/workflows):

1. *Actions → Bump version → Run workflow*, choosing patch, minor or major.
2. That raises the version in `package.json`, `src-tauri/tauri.conf.json` and
   `src-tauri/Cargo.toml` (and `Cargo.lock`), commits, tags, and starts `release.yml`.
3. `release.yml` runs the checks and tests (skipped when `main`'s CI already passed for the code,
   since the release commit only changes versions), builds the AppImage, `.deb` and `.rpm` on
   Ubuntu 24.04 (`packages.yml`, which also starts the AppImage and the `.deb` once), signs them,
   and attaches them to a GitHub release, with `latest.json` for the update button, `SHA256SUMS` and
   a [build attestation](https://docs.github.com/en/actions/concepts/security/artifact-attestations)
   (`gh attestation verify <file> -R firsttris/laufzeit`).

A release can read only `main`'s cache, so `packages.yml` also runs on `main` when `Cargo.lock` changes
and twice a week. It keeps the patched Tauri CLI and the compiled dependencies there.

**Signing.** Laufzeit installs an update only if it's signed with the key whose public half is
`PUBLIC_KEY` in `src-tauri/src/commands/updates.rs`, for exactly the version and kind of
package it's offered as (the file name counts, so sign the packages under their final names). The
private half is made with `bun run tauri signer generate -w ~/.tauri/laufzeit.key` and lives in two
repository secrets, which only the job that signs can read:

```bash
gh secret set TAURI_SIGNING_PRIVATE_KEY --repo firsttris/laufzeit < ~/.tauri/laufzeit.key
```

```bash
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo firsttris/laufzeit
```

Without them the release stops at *Sign*; set them and choose *Re-run failed jobs*. Keep a copy of
the key: whoever has a Laufzeit with the old public key can't update to one signed with another.
`scripts/release-manifest.ts` checks every signature against the built-in key before publishing.

The AppImage is published as `laufzeit_<version>_x86_64.AppImage` (up to 0.3.4 as
`…_amd64.AppImage`, up to 0.1.10 as `…_amd64-ubuntu-compat.AppImage`). It bundles Chromium (CEF) and GTK 4 from its build environment
(Ubuntu 24.04), so it needs glibc 2.39 or newer.

The AppImage carries the Flatpak's metainfo as `usr/share/metainfo/laufzeit.appdata.xml`:
`scripts/appimage-metainfo.sh` (Tauri's `beforeBundleCommand`) points its launchable at the
AppImage's desktop entry and sets the release entry. The AppImage catalog
([appimage.github.io](https://appimage.github.io/)) takes the description, screenshots and links
from this file, so edit `flatpak/io.github.firsttris.Laufzeit.metainfo.xml` for both.

## Documentation website

These pages are published at [firsttris.github.io/laufzeit](https://firsttris.github.io/laufzeit/),
built from `docs/` with [Zensical](https://zensical.org/), the successor of MkDocs Material, which
reads `mkdocs.yml` as it is. The navigation and theme are in `mkdocs.yml`; the home page
(`docs/index.md`) is a tour in pictures with its own styles (`docs/assets/stylesheets/home.css`), and
`overrides/main.html` adds what search engines and link previews read (Open Graph, structured data).

`.github/workflows/docs.yml` builds the site with `zensical build --strict` for every pull request that
changes the docs, which fails on broken links and anchors, and publishes it to GitHub Pages on every
push to `main`. Changes to the docs alone don't run the main CI.

To preview the site locally:

```bash
python3 -m venv .venv && . .venv/bin/activate
pip install -r requirements-docs.txt
zensical serve   # http://127.0.0.1:8000, reloads on every change
```

Links between pages stay plain relative Markdown links (`user-guide.md#artwork`), so the docs read the
same on GitHub and on the website.
