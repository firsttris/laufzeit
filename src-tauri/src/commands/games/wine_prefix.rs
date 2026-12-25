//! Setting up a prefix for a Wine runner; Proton does it by itself.

use std::fs;
use std::path::{Path, PathBuf};

use tauri::AppHandle;

use super::prefix_setup::{
    discard_half_setup, other_setup_ends, prefix_is_set_up, steer_profile_to_steamuser,
    update_was_cut_off, SETUP_IS_UPDATE, SETUP_MARKER,
};
use super::{append_log_note, log_stdio};
use crate::commands::graphics_layers::{ensure_directx_layer_cache, ensure_wine_mono_msi};
use crate::commands::runners::{runner_command, wine_binary};
use crate::commands::saves::{linked_documents, unlink_documents};
use crate::models::Runner;

/// Symlinks `dst_path` to `src_path`'s fully-resolved target, replacing
/// whatever (if anything) is already there — unless it's already correctly
/// linked, in which case it's left untouched. A missing `src_path` is not an
/// error: it just means this particular file isn't relevant (Direct3D
/// modules a given layer doesn't provide, e.g. DXVK has no d3d12). A link
/// left dangling by a switch to a version without that file is removed, so
/// Wine falls back to its builtin.
pub(super) fn relink_if_needed(src_path: &Path, dst_path: &Path) -> Result<(), String> {
    let Ok(resolved_src) = fs::canonicalize(src_path) else {
        if dst_path.is_symlink() && !dst_path.exists() {
            fs::remove_file(dst_path)
                .map_err(|e| format!("Could not remove {}: {e}", dst_path.display()))?;
        }
        return Ok(());
    };
    if fs::canonicalize(dst_path).ok().as_deref() == Some(resolved_src.as_path()) {
        return Ok(());
    }
    if fs::symlink_metadata(dst_path).is_ok() {
        fs::remove_file(dst_path)
            .map_err(|e| format!("Could not remove {}: {e}", dst_path.display()))?;
    }
    std::os::unix::fs::symlink(&resolved_src, dst_path)
        .map_err(|e| format!("Could not link {}: {e}", dst_path.display()))
}

/// Direct3D/DXGI modules DXVK provides, and D3D12 modules VKD3D-Proton
/// provides — preferred as native since a plain Wine build's own builtin
/// implementations of these are the unaccelerated, OpenGL-backed ones
/// DXVK/VKD3D-Proton exist to replace. Builtin stays the fallback (`n,b`,
/// as Bottles does) for a module the cached release doesn't ship, e.g.
/// `d3d8` in DXVK before 2.1, which would otherwise not load at all.
const DXVK_MODULES: &[&str] = &["d3d8", "d3d9", "d3d10core", "d3d11", "dxgi"];
const VKD3D_MODULES: &[&str] = &["d3d12", "d3d12core"];

/// Re-links DXVK and VKD3D-Proton's DLLs (from the shared cache — see
/// `graphics_layers::ensure_directx_layer_cache`) into a Wine prefix's
/// `system32`/`syswow64`, and returns the `WINEDLLOVERRIDES` value that
/// forces wine to actually load them. Mirrors PortProton's own
/// `CP_DXVK_FILES`/`CP_VKD3D_FILES` handling in `functions_helper`: a
/// prefix imported from another tool, or last used with a Proton runner,
/// may have these files pointing at a different build or be missing them
/// entirely, so they're re-linked on every launch rather than once.
pub(super) fn sync_directx_overrides_from_cache(
    cache_dir: &Path,
    prefix_path: &Path,
) -> Result<String, String> {
    let windows_dir = prefix_path.join("drive_c/windows");
    let win32 = is_win32_prefix(prefix_path);

    for (layer_dir, dir64, dir32, modules) in [
        ("dxvk", "x64", "x32", DXVK_MODULES),
        ("vkd3d-proton", "x64", "x86", VKD3D_MODULES),
    ] {
        // A 32-bit prefix's `system32` holds 32-bit DLLs, and it has no
        // `syswow64` at all.
        let targets: &[(&str, &str)] = if win32 {
            &[(dir32, "system32")]
        } else {
            &[(dir64, "system32"), (dir32, "syswow64")]
        };
        for &(arch_dir, subdir) in targets {
            let src_dir = cache_dir.join(layer_dir).join(arch_dir);
            let dst_dir = windows_dir.join(subdir);
            if !dst_dir.is_dir() {
                continue;
            }
            for module in modules {
                let file_name = format!("{module}.dll");
                relink_if_needed(&src_dir.join(&file_name), &dst_dir.join(&file_name))?;
            }
        }
    }

    let modules: Vec<&str> = DXVK_MODULES
        .iter()
        .chain(VKD3D_MODULES.iter())
        .copied()
        .collect();
    Ok(format!("{}=n,b", modules.join(",")))
}

/// Whether a prefix was created as 32-bit only (`WINEARCH=win32`), as older
/// prefixes imported from other tools sometimes are. Wine records that in
/// the header of `system.reg`, e.g. `#arch=win32`.
pub(crate) fn is_win32_prefix(prefix_path: &Path) -> bool {
    use std::io::Read;
    let mut header = String::new();
    fs::File::open(prefix_path.join("system.reg"))
        .and_then(|file| file.take(512).read_to_string(&mut header))
        .is_ok_and(|_| header.lines().any(|line| line.trim() == "#arch=win32"))
}

/// Whether a prefix is to get wine-mono: not when it's there already
/// (`drive_c/windows/mono/`, where the installer places it), unless the
/// prefix was just updated for another Wine, which wants its own version; and
/// not over Microsoft's .NET Framework, which winetricks put in its place
/// (`dotnet11` to `dotnet481`). The .NET runtimes (`dotnet6` to `dotnet10`)
/// don't replace it.
pub(super) fn wants_wine_mono(prefix_path: &Path, updated: bool) -> bool {
    let native = fs::read_to_string(prefix_path.join("winetricks.log")).is_ok_and(|log| {
        log.lines().any(|verb| {
            verb.trim()
                .strip_prefix("dotnet")
                .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
                .is_some_and(|version| version.len() > 1 && version != "10")
        })
    });
    !native && (updated || !prefix_path.join("drive_c/windows/mono").is_dir())
}

/// Whether Wine would update the prefix by itself on its next start, since
/// it was last set up by another Wine: it compares the time it noted in the
/// prefix with that of its `wine.inf`. Doing it up front keeps its dialogs
/// about wine-mono and wine-gecko away (`WINEBOOT_DLL_OVERRIDES`).
pub(super) fn outdated_for(prefix_path: &Path, runner_path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(inf) = fs::metadata(runner_path.join("share/wine/wine.inf")) else {
        return false;
    };
    let noted = fs::read_to_string(prefix_path.join(".update-timestamp")).unwrap_or_default();
    let noted = noted.trim();
    noted != "disable" && noted != inf.mtime().to_string()
}

/// Installs wine-mono into `prefix_path` via `msiexec`. Wine
/// looks for it there whenever an app tries to host a .NET assembly, and,
/// finding it missing, shows its own "Wine Mono Installation" dialog asking
/// to download and install it — which would otherwise pop up unprompted on
/// whatever needs it first. Proton bundles Mono and installs it
/// automatically via its own wrapper script; a plain Wine build (e.g.
/// Kron4ek) doesn't, so this does the same job for a Wine-kind runner.
async fn install_wine_mono(
    app: &AppHandle,
    wine: &Path,
    runner_path: &Path,
    prefix_path: &Path,
    log_path: &Path,
) -> Result<(), String> {
    let msi_path = ensure_wine_mono_msi(app, runner_path).await?;
    let prefix_str = prefix_path
        .to_str()
        .ok_or_else(|| format!("Prefix path is not valid UTF-8: {}", prefix_path.display()))?;
    let msi_str = msi_path
        .to_str()
        .ok_or_else(|| format!("Installer path is not valid UTF-8: {}", msi_path.display()))?;

    let (out, err) = log_stdio(log_path)?;
    let status = runner_command(wine, [("WINEPREFIX", prefix_str)])
        .args(["msiexec", "/i", msi_str, "/qn"])
        .stdout(out)
        .stderr(err)
        .status()
        .await
        .map_err(|e| format!("Could not run wine-mono installer: {e}"))?;

    if !status.success() {
        return Err(format!("wine-mono installer exited with status {status}"));
    }
    Ok(())
}

/// `WINEDLLOVERRIDES` for a fresh prefix's wineboot. Without `mscoree` and
/// `mshtml`, wineboot looks for wine-mono and wine-gecko, and a plain Wine
/// build (e.g. Kron4ek) ships neither, so Wine would ask to download each in
/// a dialog of its own. Mono is installed right after (`install_wine_mono`);
/// Gecko is left out, as Lutris does by default. `winemenubuilder.exe` stays
/// off here too, as in `run_game`.
const WINEBOOT_DLL_OVERRIDES: &str = "mscoree,mshtml=;winemenubuilder.exe=";

/// Has Wine set up a prefix that isn't yet, or update one of another Wine.
/// Whether it was an update.
pub(super) async fn set_up_wine_prefix(
    wine: &Path,
    runner_path: &Path,
    prefix_path: &Path,
    log_path: &Path,
    on_initializing: &(dyn Fn() + Sync),
) -> Result<bool, String> {
    other_setup_ends(prefix_path).await;
    let prefix_path_str = prefix_path.to_string_lossy();

    // A prefix is created without ever running wineboot (see `add_prefix`),
    // so an empty or half set up one is initialized here on first use.
    let fresh = !prefix_is_set_up(prefix_path) && !update_was_cut_off(prefix_path);
    let outdated =
        !fresh && (update_was_cut_off(prefix_path) || outdated_for(prefix_path, runner_path));
    // Must run before wineboot's first initialization of this prefix (see
    // `steer_profile_to_steamuser`), but is otherwise idempotent, so it's
    // simplest to just always ensure it — cheap, and self-healing if
    // something ever removed the symlink.
    steer_profile_to_steamuser(prefix_path)?;
    if fresh || outdated {
        on_initializing();
        let marker = prefix_path.join(SETUP_MARKER);
        // Not by a first setup that failed or was cut off.
        let linked_before =
            (outdated || !marker.exists()) && linked_documents(prefix_path).is_some();
        discard_half_setup(prefix_path)?;
        let kind = if outdated { SETUP_IS_UPDATE } else { "" };
        let locked = fs::File::create(&marker)
            .and_then(|mut file| {
                std::io::Write::write_all(&mut file, kind.as_bytes()).map(|()| file)
            })
            .map_err(|e| format!("Could not write {}: {e}", marker.display()))?;
        let _ = locked.try_lock();
        let (out, err) = log_stdio(log_path)?;
        let env = [
            ("WINEPREFIX", prefix_path_str.as_ref()),
            ("WINEDLLOVERRIDES", WINEBOOT_DLL_OVERRIDES),
        ];
        let status = runner_command(wine, env)
            .arg("wineboot")
            .args(outdated.then_some("-u"))
            .stdout(out)
            .stderr(err)
            .status()
            .await
            .map_err(|e| format!("Could not initialize prefix: {e}"))?;
        if !status.success() && fresh {
            return Err(format!("Prefix initialization failed with status {status}"));
        }
        // Wine links an empty `Documents` to the user's, where a game's saves
        // are in no backup. One that was linked before may have saves in it.
        if !linked_before {
            let _ = unlink_documents(prefix_path);
        }
        let _ = fs::remove_file(&marker);
    }
    Ok(outdated)
}

/// Readies a Wine runner's launch and returns its `wine` binary, which the
/// game is launched with directly. Unlike Proton, a plain Wine build does
/// none of its own prefix setup, so that happens here: a fresh prefix gets
/// initialized with wineboot, wine-mono installed, and DXVK/VKD3D-Proton
/// linked in (see `sync_directx_overrides_from_cache`), with the
/// `WINEDLLOVERRIDES` entries those need appended to `dll_overrides`.
pub(super) async fn prepare_wine(
    app: &AppHandle,
    token: Option<&str>,
    runner: &Runner,
    prefix_path: &Path,
    log_path: &Path,
    on_initializing: &(dyn Fn() + Sync),
    dll_overrides: &mut Vec<String>,
) -> Result<PathBuf, String> {
    let wine = wine_binary(&runner.path, is_win32_prefix(prefix_path))?;
    let updated =
        set_up_wine_prefix(&wine, &runner.path, prefix_path, log_path, on_initializing).await?;
    if wants_wine_mono(prefix_path, updated) {
        // Only .NET programs need it, so most games run without.
        if let Err(e) = install_wine_mono(app, &wine, &runner.path, prefix_path, log_path).await {
            append_log_note(log_path, &format!("[laufzeit] No wine-mono: {e}\n"));
        }
    }
    let cache = ensure_directx_layer_cache(app, token).await?;
    dll_overrides.push(sync_directx_overrides_from_cache(&cache, prefix_path)?);

    // Proton only re-copies its own DXVK/VKD3D (and builtin DLLs) into a
    // prefix when its `config_info` marker says the prefix was last set up
    // differently. The files were just replaced here, so drop that marker —
    // otherwise switching this prefix back to the same Proton runner later
    // would keep running on this upstream DXVK instead of Proton's own.
    let config_info = prefix_path.join("config_info");
    if config_info.exists() {
        fs::remove_file(&config_info)
            .map_err(|e| format!("Could not remove {}: {e}", config_info.display()))?;
    }

    Ok(wine)
}
