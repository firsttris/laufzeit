mod browser_profile;
mod cli;
mod commands;
mod config;
mod env;
mod error;
mod game_control;
mod host_env;
mod http;
mod locale;
mod lock;
mod migration;
mod models;
mod portal;
mod primary_output;
#[cfg(test)]
mod test_util;
mod tray;
mod udisks;

use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering};

use tauri::{Emitter, Manager, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use host_env::flatpak_id;

use commands::about::open_release_notes;
use commands::backup::{
    create_backup, get_backup_config, inspect_backup, list_backups, native_library, restore_backup,
    save_backup_config,
};
use commands::big_picture::fills_screen;
use commands::compatibility::get_compatibility;
use commands::flatpak_extensions::missing_flatpak_extensions;
use commands::game_info::get_game_info;
use commands::game_sources::{get_game_sources_config, save_game_sources_config};
use commands::games::{
    add_game, create_desktop_shortcut, create_menu_shortcut, end_games_on_signal,
    ensure_install_desktop_entry, kill_game, launch_game, launch_game_headless, list_active_games,
    list_games, remove_game, run_installer, take_pending_install, take_pending_launch, update_game,
    LaunchingGames, PendingInstall, PendingLaunch, RunningGames,
};
use commands::github::{get_github_config, save_github_config};
use commands::graphics::{get_graphics_config, mako_available, save_graphics_config};
use commands::graphics_cards::list_graphics_cards;
use commands::graphics_layers::{
    get_directx_layers_status, list_directx_layer_versions, set_directx_layer_version,
    update_directx_layers,
};
use commands::import::{import_games, list_importable_games};
use commands::latest_runners::use_latest_runners;
use commands::library::{
    create_category, delete_category, get_library, rename_category, set_favorite, set_hidden,
    set_in_category, set_test_status,
};
use commands::locale::set_ui_locale;
use commands::logs::open_log;
use commands::mangohud::{get_mangohud_config, save_mangohud_config};
use commands::performance::{
    check_max_map_count, check_ntsync, fix_max_map_count, get_performance_config,
    save_performance_config,
};
use commands::prefixes::{add_prefix, create_prefix, delete_prefix, list_prefixes, prefix_states};
use commands::proton_options::{get_proton_config, list_proton_options, save_proton_config};
use commands::runner_downloads::{
    download_runner, list_runner_releases, list_runner_sources, remove_leftovers,
};
use commands::runners::{delete_runner, list_runners};
use commands::saves::{back_up_saves, delete_save_backup, list_save_backups, restore_saves};
use commands::steam::{export_to_steam, list_steam_games, remove_from_steam};
use commands::steam_match::{search_steam_games, set_steam_game};
use commands::steamgriddb::{
    get_game_icon, get_steamgriddb_config, list_steamgriddb_artwork, list_steamgriddb_grids,
    list_steamgriddb_icons, remove_game_artwork, remove_game_cover, remove_game_icon,
    save_steamgriddb_config, search_steamgriddb_games, set_game_artwork, set_game_cover,
    set_game_icon,
};
use commands::stores::cloud::{set_cloud_saves, sync_cloud_saves};
use commands::stores::maintain::{check_store_updates, maintain_store_game};
use commands::stores::{
    cancel_store_install, connect_store, delete_partial_install, disconnect_store, free_disk_space,
    get_store_install_defaults, install_store_game, list_partial_installs, list_store_accounts,
    list_store_games, list_store_installs, login_store_in_app, open_store_login,
    sync_due_store_library, sync_store_library, uninstall_store_game, StoreInstalls,
};
use commands::trailer::get_trailer_sound;
use commands::umu::{get_umu_status, install_umu, latest_umu_version};
use commands::umu_database::search_umu_ids;
use commands::wine_tools::launch_wine_tool;
use commands::winetricks::{
    install_winetricks_verbs, list_all_winetricks_verbs, list_installed_winetricks_verbs,
};
use config::{load_config, watch_config_file, ConfigFileStamp};
use locale::LocaleState;
use lock::LockExt;
use tray::{
    check_tray_host, hide_main_window, rebuild_tray_menu, setup_tray, show_and_focus,
    TrayAvailable, WindowVisible,
};

/// Checks the real (not effective) UID via `/proc/self/status`, mirroring
/// what PortProton's own launcher script checks via `id -u`. A prefix set up
/// or run as root ends up with root-owned files inside it, which the user's
/// normal desktop session then can't use or clean up without `sudo` — worth
/// catching before it happens rather than after. Batocera intentionally runs
/// its whole userspace as root, so it's exempted the same way PortProton
/// exempts it.
fn running_as_root() -> bool {
    if Path::new("/userdata/system/batocera.conf").exists() {
        return false;
    }
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return false;
    };
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .and_then(|rest| rest.split_whitespace().next())
        .is_some_and(|real_uid| real_uid == "0")
}

/// Looks for `--launch <game-id>` among the process args, as invoked by a
/// shortcut created via `create_desktop_shortcut` or `create_menu_shortcut`.
fn find_launch_arg(args: &[String]) -> Option<String> {
    find_flag_arg(args, "--launch")
}

/// Looks for `--run <game-id>` among the process args, as invoked by Steam
/// for a game exported to it (see `commands::steam`): the game then runs
/// without any window, and the app exits with it.
fn find_run_arg(args: &[String]) -> Option<String> {
    find_flag_arg(args, "--run")
}

/// The exit code set by `exit_with`.
static EXIT_CODE: AtomicI32 = AtomicI32::new(0);

/// Ends the app with an exit code. The CEF runtime ends with 0 whatever
/// `AppHandle::exit` was given, so it's kept here until the app has ended.
pub(crate) fn exit_with(app: &tauri::AppHandle, code: i32) {
    EXIT_CODE.store(code, Ordering::SeqCst);
    app.exit(code);
}

pub(crate) fn exit_code() -> i32 {
    EXIT_CODE.load(Ordering::SeqCst)
}

/// Looks for `--install <exe-path>` among the process args, as invoked by the
/// "Mit Laufzeit installieren" file-manager context menu entry (see
/// `ensure_install_desktop_entry`).
fn find_install_arg(args: &[String]) -> Option<String> {
    find_flag_arg(args, "--install")
}

fn find_flag_arg(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].clone())
}

/// The browser engine: Chromium through CEF (Cargo.toml says why not WebKitGTK).
///
/// Chromium as CEF builds it talks to Google on its own: secure DNS probes, sign-in state,
/// search, the translation model, network time and component updates. Laufzeit only shows its
/// own pages, so each is switched off, and Google's sign-in, search, update and translation-model
/// addresses point to a closed local port. Switches need their dashes: without them and a value
/// the runtime appends them as plain arguments, which Chromium ignores. The same switches as
/// Schreibzeug's (Speicherstadt/schreibzeug, apps/desktop/src-tauri/src/lib.rs), which checked
/// them against a net log.
pub(crate) fn runtime(with_window: bool) -> tauri_runtime_cef::Cef {
    const NOWHERE: &str = "http://127.0.0.1:9";
    const OFF: [&str; 6] = [
        "--disable-background-networking",
        "--disable-component-update",
        "--disable-domain-reliability",
        "--disable-sync",
        "--no-default-browser-check",
        "--no-pings",
    ];
    let elsewhere = [
        ("--gaia-url", NOWHERE.to_owned()),
        ("--google-base-url", NOWHERE.to_owned()),
        ("--component-updater", format!("url-source={NOWHERE}")),
        ("--translate-ranker-model-url", NOWHERE.to_owned()),
    ];
    // Inside a Flatpak, Chromium cannot set up its own process sandbox (no user namespaces, no
    // setuid helper) and would stop with "No usable sandbox!"; Flatpak's sandbox stands in for it,
    // as for other Chromium-based apps there that do without zypak.
    let sandbox = if flatpak_id().is_some() {
        tauri_runtime_cef::SandboxPolicy::Disabled
    } else {
        tauri_runtime_cef::SandboxPolicy::Auto
    };
    let cef = tauri_runtime_cef::Cef::default()
        .sandbox(sandbox)
        .profile_preference("safebrowsing.enabled", false)
        .profile_preference("signin.allowed", false)
        .profile_preference("translate.enabled", false)
        .global_preference("dns_over_https.mode", "off")
        .spell_checking(false)
        .disable_features(["DnsOverHttps", "NetworkTimeServiceQuerying"]);
    let cef = match browser_profile::claim(&env::process, with_window) {
        Some(profile) => cef.root_cache_path(profile),
        None => cef,
    };
    let cef = OFF.into_iter().fold(cef, |cef, switch| {
        cef.command_line_arg(switch, None::<String>)
    });
    elsewhere.into_iter().fold(cef, |cef, (switch, value)| {
        cef.command_line_arg(switch, Some(value))
    })
}

/// What of the window is as it was left on the next start: the size, position
/// and maximized state. Not its visibility: quitting from the tray while the
/// window is hidden must not make the next start hidden too. Nor that it
/// filled the screen: that's Big Picture's, and the next start may well be in
/// the desktop view, which has no way out of it.
fn remembered_window_state() -> tauri_plugin_window_state::StateFlags {
    use tauri_plugin_window_state::StateFlags;
    StateFlags::all() - StateFlags::VISIBLE - StateFlags::FULLSCREEN
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    // Generated once: it embeds the frontend, which a second expansion would
    // put into the binary twice.
    let context = tauri::generate_context!();
    // Before anything reads the config, from the window, a shortcut, Steam
    // or the command line alike. Not as root, which would move root's own.
    if !running_as_root() {
        migration::migrate_from_prefixr(&env::process);
        migration::migrate_skill(&env::process);
    }
    if cli::is_cli(&args) {
        cli::run(&args, context);
    }
    let run_game_id = find_run_arg(&args);
    // GTK names the window after the program: its Wayland app_id and X11
    // WM_CLASS. In a Flatpak that has to be the app ID, or the desktop can't
    // match the window to the Flatpak's desktop file (taskbar icon, pinning).
    // Lutris does the same (`GLib.set_prgname`). Natively the name stays.
    if let Some(id) = flatpak_id() {
        glib::set_prgname(Some(id.as_str()));
    }

    let mut builder = tauri::Builder::default().runtime(runtime(run_game_id.is_none()));
    // A `--run` game runs in a process of its own, next to an open Laufzeit,
    // so it stays out of the single-instance handoff.
    if run_game_id.is_none() {
        // Must be the first plugin registered (see tauri-plugin-single-instance's
        // own docs) — this is what makes a second "Mit Laufzeit installieren"
        // click or a desktop shortcut, while Laufzeit is already running, hand
        // its `--install <path>` or `--launch <id>` off to this instance
        // instead of opening a second window.
        //
        // Either is stored before the event goes out: a webview that isn't
        // listening yet (the first instance is still starting up) picks it
        // up through `take_pending_*` once it is, and one that is listening
        // takes it on the event, so it's handled exactly once either way.
        let single_instance =
            tauri_plugin_single_instance::Builder::new().callback(|app, argv, _cwd| {
                if let Some(game_id) = find_launch_arg(&argv) {
                    if let Some(state) = app.try_state::<PendingLaunch>() {
                        *state.0.locked() = Some(game_id);
                    }
                    let _ = app.emit("pending-launch", ());
                    return;
                }
                let Some(exe_path) = find_install_arg(&argv) else {
                    show_and_focus(app);
                    rebuild_tray_menu(app);
                    return;
                };
                if let Some(state) = app.try_state::<PendingInstall>() {
                    *state.0.locked() = Some(exe_path);
                }
                let _ = app.emit("pending-install", ());
                show_and_focus(app);
                rebuild_tray_menu(app);
            });
        // In a Flatpak, a name below the app ID: an app may only own those, and
        // the default (the Tauri identifier, `com.tristan.laufzeit`) isn't one, so
        // a second start opened a second window (seen in the Flatpak spike).
        let single_instance = match flatpak_id() {
            Some(id) => single_instance.dbus_id(id),
            None => single_instance,
        };
        builder = builder.plugin(single_instance.build());
        // Not where the window always fills the screen: the size of the screen
        // would be remembered as the window's on the desktop.
        if !fills_screen(false, &env::process) {
            builder = builder.plugin(
                tauri_plugin_window_state::Builder::default()
                    .with_state_flags(remembered_window_state())
                    .build(),
            );
        }
    }
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            // Managed first and only ever from an env-var best guess here:
            // the frontend (and its own locale detection/choice) doesn't
            // exist yet to ask, and won't until well after these two
            // dialogs could already have fired. It calls `set_ui_locale`
            // once it's up, correcting this guess for everything after.
            app.manage(LocaleState::default());
            // A KWin script a crashed Laufzeit left loaded would go on moving
            // every Wine window to its monitor.
            std::thread::spawn(primary_output::unload_leftover_kwin_script);
            let startup_locale = app.state::<LocaleState>().get();

            if running_as_root() {
                let message = locale::text(startup_locale, "native_root_message", &[]);
                let title = locale::text(startup_locale, "native_root_title", &[]);
                app.dialog()
                    .message(message)
                    .title(title)
                    .kind(MessageDialogKind::Error)
                    .blocking_show();
                std::process::exit(1);
            }

            // A config that can't be read is left exactly as it is: starting
            // with an empty one instead would overwrite the user's library
            // on the next save.
            app.manage(ConfigFileStamp::now(app.handle()));
            let config = match load_config(app.handle()) {
                Ok(config) => config,
                Err(message) => {
                    let body = locale::text(
                        startup_locale,
                        "native_config_message",
                        &[("error", &message)],
                    );
                    let title = locale::text(startup_locale, "native_config_title", &[]);
                    app.dialog()
                        .message(body)
                        .title(title)
                        .kind(MessageDialogKind::Error)
                        .blocking_show();
                    std::process::exit(1);
                }
            };
            app.manage(std::sync::Mutex::new(config));
            app.manage(PendingLaunch(std::sync::Mutex::new(find_launch_arg(&args))));
            app.manage(PendingInstall(std::sync::Mutex::new(find_install_arg(
                &args,
            ))));
            app.manage(RunningGames::default());
            app.manage(LaunchingGames::default());
            app.manage(StoreInstalls::default());
            app.manage(WindowVisible::new(true));

            if let Some(game_id) = run_game_id {
                launch_game_headless(app.handle(), game_id);
                return Ok(());
            }
            // The window is created here rather than by Tauri itself (see
            // `"create": false` in tauri.conf.json), so a `--run` launch
            // never shows one.
            for window in app.config().app.windows.clone() {
                WebviewWindowBuilder::from_config(app.handle(), &window)?
                    .fullscreen(fills_screen(window.fullscreen, &env::process))
                    .build()?;
            }
            watch_config_file(app.handle());
            end_games_on_signal(app.handle());
            // Best-effort and off the startup path: once a day, so a change
            // (the user's, an agent's) can always be undone. Laufzeit may
            // stay in the tray for weeks, so it's looked at again and again.
            let backup_app = app.handle().clone();
            std::thread::spawn(move || {
                config::save_migrated(&backup_app);
                loop {
                    commands::backup::daily_backup(&backup_app);
                    std::thread::sleep(std::time::Duration::from_secs(60 * 60));
                }
            });
            check_tray_host(app.handle());
            // Without a tray icon Laufzeit still has to start: closing the
            // window then quits instead of hiding into a tray that isn't there.
            if let Err(err) = setup_tray(app.handle()) {
                eprintln!("Laufzeit: no tray icon: {err}");
                app.state::<TrayAvailable>().mark_missing();
            }
            // Best-effort: a file manager's "Öffnen mit" context menu working
            // is a nice-to-have, not something worth failing startup over —
            // or delaying it for, since it waits on update-desktop-database.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let _ = ensure_install_desktop_entry(&handle);
                commands::menu_icon::refresh_menu_icons();
                // Shortcuts made by Prefixr, the name Laufzeit had before.
                let (games, runners_dir) = {
                    let config = handle.state::<config::ConfigState>();
                    let config = config.locked();
                    (config.games.clone(), config.runners_dir.clone())
                };
                remove_leftovers(&runners_dir);
                if let Ok(dir) = commands::graphics_layers::cache_dir(&handle) {
                    remove_leftovers(&dir);
                }
                commands::updates::remove_cut_off_updates(&handle);
                commands::games::relink_legacy_shortcuts(&handle, &games);
                commands::steam::relink_legacy_shortcuts(&games);
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window only hides it — the app keeps running in the
            // tray so a launched game (and the ability to kill it if it hangs)
            // isn't tied to the window staying open. "Beenden" in the tray
            // menu is the actual quit.
            //
            // Without a tray to come back from, closing quits as usual —
            // unless a game is launching or running, whose window is then
            // only minimized so it stays reachable to end the game.
            if window.label() != "main" {
                return;
            }
            let WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            let app = window.app_handle();
            api.prevent_close();
            if app.state::<TrayAvailable>().get() {
                hide_main_window(app);
                rebuild_tray_menu(app);
            } else if !app.state::<LaunchingGames>().ids().is_empty()
                || app.state::<StoreInstalls>().count() > 0
            {
                let _ = window.minimize();
            } else {
                app.exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_runners,
            use_latest_runners,
            delete_runner,
            list_proton_options,
            list_games,
            add_game,
            update_game,
            remove_game,
            launch_game,
            kill_game,
            list_active_games,
            take_pending_launch,
            take_pending_install,
            run_installer,
            create_desktop_shortcut,
            create_menu_shortcut,
            export_to_steam,
            remove_from_steam,
            list_steam_games,
            add_prefix,
            create_prefix,
            delete_prefix,
            list_prefixes,
            prefix_states,
            list_runner_sources,
            list_runner_releases,
            download_runner,
            get_mangohud_config,
            save_mangohud_config,
            get_performance_config,
            save_performance_config,
            get_graphics_config,
            list_graphics_cards,
            save_graphics_config,
            mako_available,
            get_directx_layers_status,
            list_directx_layer_versions,
            set_directx_layer_version,
            missing_flatpak_extensions,
            native_library,
            update_directx_layers,
            get_proton_config,
            save_proton_config,
            check_max_map_count,
            check_ntsync,
            fix_max_map_count,
            install_winetricks_verbs,
            list_all_winetricks_verbs,
            list_installed_winetricks_verbs,
            launch_wine_tool,
            get_steamgriddb_config,
            get_game_sources_config,
            save_game_sources_config,
            save_steamgriddb_config,
            search_steamgriddb_games,
            list_steamgriddb_grids,
            list_steamgriddb_icons,
            set_game_cover,
            remove_game_cover,
            set_game_icon,
            get_game_icon,
            remove_game_icon,
            list_steamgriddb_artwork,
            set_game_artwork,
            remove_game_artwork,
            get_github_config,
            save_github_config,
            get_umu_status,
            install_umu,
            latest_umu_version,
            search_umu_ids,
            set_ui_locale,
            open_log,
            open_release_notes,
            commands::big_picture::starts_in_big_picture,
            commands::big_picture::set_fullscreen,
            commands::updates::check_for_update,
            commands::updates::open_update_page,
            commands::updates::install_update,
            commands::updates::restart_after_update,
            list_store_accounts,
            open_store_login,
            login_store_in_app,
            connect_store,
            disconnect_store,
            sync_store_library,
            sync_due_store_library,
            list_store_games,
            get_store_install_defaults,
            install_store_game,
            list_store_installs,
            cancel_store_install,
            list_partial_installs,
            delete_partial_install,
            free_disk_space,
            uninstall_store_game,
            check_store_updates,
            maintain_store_game,
            create_backup,
            list_backups,
            inspect_backup,
            restore_backup,
            list_importable_games,
            import_games,
            sync_cloud_saves,
            set_cloud_saves,
            list_save_backups,
            back_up_saves,
            restore_saves,
            delete_save_backup,
            get_backup_config,
            save_backup_config,
            get_library,
            set_favorite,
            set_hidden,
            create_category,
            rename_category,
            delete_category,
            set_in_category,
            set_test_status,
            get_compatibility,
            get_game_info,
            search_steam_games,
            set_steam_game,
            get_trailer_sound
        ])
        .run(context)
        .expect("error while running tauri application");
    std::process::exit(exit_code());
}

#[cfg(test)]
mod tests;
