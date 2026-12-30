# Patches for the Tauri CLI (temporary)

`scripts/tauri.ts` builds the Tauri CLI from Tauri's sources at the version in `package.json` (tag
`tauri-cli-v<version>`) with these patches applied, and `bun run tauri` uses it instead of the
published CLI. The same workaround as in Schreibzeug.

## tauri-cli-cef-angle-optional.patch

The bundler copies `libEGL.so` and `libGLESv2.so` from the CEF distribution into every Linux package
(`crates/tauri-bundler/src/bundle/linux/debian.rs`, `rpm.rs`, `appimage/sharun_cef.rs`). CEF 154 and
newer no longer ship them on Linux, so the .deb, the .rpm and the AppImage fail. The patch skips the
two when CEF has none; Chromium then uses the system's `libEGL.so.1` and `libGLESv2.so.2`.
Everything else CEF needs stays required.

## tauri-cli-cef-desktop-template.patch

The menu entry comes from `src-tauri/linux/laufzeit.desktop` (`desktopTemplate` in
`tauri.conf.json`), but the CEF AppImage ignores that setting and writes Tauri's own entry, with the
name in lower case. The patch gives it the .deb's template, as Tauri's AppImage without CEF does.

## Settings for the AppImage

`scripts/tauri.ts` also sets variables for quick-sharun, which the bundler runs to make the
AppImage (a value already set wins):

- `STRACE_BINARY=laufzeit`: quick-sharun starts every binary for a few seconds to find the libraries
  it loads, and cannot stop one that keeps running without a terminal. Only the app is traced.
- `ANYLINUX_LIB=0`: its `anylinux.c` was removed from pkgforge-dev/Anylinux-AppImages, so its
  download fails; the library is an optional compatibility helper.
- `DEPLOY_PULSE=1`: Chromium only opens libpulse once it plays something, so it has to be bundled
  explicitly; without it the window can be silent.
- `ADD_PERMA_ENV_VARS=REUSE_CHECK_DELAY=0s`: written into the AppImage's runtime
  ([uruntime](https://github.com/VHSgunzo/uruntime)). By default it keeps the mount for 5 s after the
  last use, and the processes waiting for that hold the caller's stdout and stderr:
  `laufzeit game list | jq` ends about 6 s after the command. With `0s` that is about 1 s (the
  runtime's own checks before it unmounts), and a start while the mount is in use still reuses it.
  It has to be `0s`: a plain `0` switches the reuse off, and uruntime 0.8.5 then names the mount
  folder after the millisecond, so programs started at once share it and mounts are left behind.
  Laufzeit takes the variable out again for the programs it starts (`src-tauri/src/host_env.rs`).

## Remove it again

Once a Tauri release copies the two only when they exist and the CEF AppImage uses the template:

- delete this folder and `scripts/tauri.ts`, moving the AppImage settings above that are still
  needed to the build step in `.github/workflows/packages.yml`;
- in `package.json`, set the `tauri` script back to `tauri`;
- in `.github/workflows/packages.yml`, remove the cache step for the patched CLI.

`scripts/tauri.ts` stops with a pointer here when a patch no longer applies to a new CLI version,
which is the usual sign that Tauri changed or fixed that code.
