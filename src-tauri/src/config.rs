use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::icons;
use crate::commands::library::LibraryConfig;
use crate::commands::prefixes::effective_prefix_path;
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{
    BackupConfig, Game, GameSourcesConfig, GitHubConfig, GraphicsConfig, MangoHudConfig,
    PerformanceConfig, PrefixInfo, ProtonConfig, SteamGridDbConfig, StoresConfig,
};

const CONFIG_FILE_NAME: &str = "config.json";

/// The full persisted application state, stored as a single JSON file in the
/// platform config directory (e.g. `~/.config/laufzeit/config.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Which one-time changes the config has been through (see
    /// `CONFIG_VERSION`).
    #[serde(default)]
    pub config_version: u32,
    pub runners_dir: PathBuf,
    #[serde(default)]
    pub prefixes: Vec<PrefixInfo>,
    #[serde(default)]
    pub games: Vec<Game>,
    #[serde(default)]
    pub mangohud: MangoHudConfig,
    #[serde(default)]
    pub performance: PerformanceConfig,
    #[serde(default)]
    pub graphics: GraphicsConfig,
    #[serde(default)]
    pub proton: ProtonConfig,
    /// DXVK/VKD3D-Proton versions the user picked for Wine runners: the
    /// layer's cache folder → release tag. A missing one follows the latest
    /// release. See `commands::graphics_layers`.
    #[serde(default)]
    pub layer_versions: BTreeMap<String, String>,
    #[serde(default)]
    pub steamgriddb: SteamGridDbConfig,
    #[serde(default)]
    pub game_sources: GameSourcesConfig,
    #[serde(default)]
    pub github: GitHubConfig,
    #[serde(default)]
    pub stores: StoresConfig,
    #[serde(default)]
    pub library: LibraryConfig,
    #[serde(default)]
    pub backup: BackupConfig,
}

/// 1: paths of prefixes point at the prefix itself (see `fix_prefix_paths`).
const CONFIG_VERSION: u32 = 1;

impl AppConfig {
    fn default_for(app: &AppHandle) -> Result<Self, String> {
        let data_dir = app
            .path()
            .app_data_dir()
            .map_err(|e| format!("Could not resolve data directory: {e}"))?;
        Ok(Self {
            config_version: CONFIG_VERSION,
            runners_dir: data_dir.join("runners"),
            prefixes: Vec::new(),
            games: Vec::new(),
            mangohud: MangoHudConfig::default(),
            performance: PerformanceConfig::default(),
            graphics: GraphicsConfig::default(),
            proton: ProtonConfig::default(),
            layer_versions: BTreeMap::new(),
            steamgriddb: SteamGridDbConfig::default(),
            game_sources: GameSourcesConfig::default(),
            github: GitHubConfig::default(),
            stores: StoresConfig::default(),
            library: LibraryConfig::default(),
            backup: BackupConfig::default(),
        })
    }
}

/// Shared, lock-protected app state managed by Tauri and injected into commands
/// as `State<ConfigState>`.
pub type ConfigState = Mutex<AppConfig>;

pub(crate) fn config_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Could not resolve config directory: {e}"))?;
    Ok(config_dir.join(CONFIG_FILE_NAME))
}

/// Holds `config.json.lock` exclusively, waiting while another process
/// holds it. A command line call that changes the config holds it from
/// reading the config until it exits, so two of them running at once can't
/// write their own older copies over each other's changes. Released when
/// the file is closed, including when the process ends in any way.
///
/// It's between processes only: a process that holds it already gets the
/// same lock again instead of waiting for itself. Within the process,
/// `begin_change` orders the changes. Always taken before `ConfigState` is
/// locked, never while holding that.
pub fn lock_config(app: &AppHandle) -> Result<Arc<fs::File>, String> {
    lock_shared(&HELD, &config_file_path(app)?.with_extension("json.lock"))
}

static HELD: Mutex<Weak<fs::File>> = Mutex::new(Weak::new());

/// The right to change the config, from reading it to saving it: no other
/// change happens meanwhile, neither in this process nor in another one.
pub struct ConfigChange<'a> {
    _in_process: MutexGuard<'a, ()>,
    _between_processes: Arc<fs::File>,
}

/// Waits for the other changes to be through. Unlike `ConfigState`, holding
/// this doesn't keep anyone from reading the config, so a restore can hold it
/// for as long as it takes. Taken before `ConfigState` is locked, and not
/// again by whoever holds it.
pub fn begin_change(app: &AppHandle) -> Result<ConfigChange<'static>, String> {
    static CHANGING: Mutex<()> = Mutex::new(());
    let path = config_file_path(app)?.with_extension("json.lock");
    begin_change_at(&CHANGING, &HELD, &path)
}

fn begin_change_at<'a>(
    changing: &'a Mutex<()>,
    held: &Mutex<Weak<fs::File>>,
    path: &Path,
) -> Result<ConfigChange<'a>, String> {
    Ok(ConfigChange {
        _in_process: changing.locked(),
        _between_processes: lock_shared(held, path)?,
    })
}

fn lock_shared(held: &Mutex<Weak<fs::File>>, path: &Path) -> Result<Arc<fs::File>, String> {
    let mut held = held.locked();
    if let Some(lock) = held.upgrade() {
        return Ok(lock);
    }
    let lock = Arc::new(lock_file(path)?);
    *held = Arc::downgrade(&lock);
    Ok(lock)
}

pub(crate) fn lock_file(path: &Path) -> Result<fs::File, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create config directory: {e}"))?;
    }
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    file.lock()
        .map_err(|e| format!("Could not lock {}: {e}", path.display()))?;
    Ok(file)
}

pub fn load_config(app: &AppHandle) -> Result<AppConfig, String> {
    let path = config_file_path(app)?;
    if !path.exists() {
        return AppConfig::default_for(app);
    }
    let invalid = |e: &dyn std::fmt::Display| format!("{} is invalid: {e}", path.display());
    close_to_others(&path);
    let raw =
        fs::read_to_string(&path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let mut value: Value = serde_json::from_str(&raw).map_err(|e| invalid(&e))?;
    migrate(&mut value);
    let mut config: AppConfig = serde_json::from_value(value).map_err(|e| invalid(&e))?;
    load_icons(app, &mut config);
    // Not every time: a look at each prefix waits long for a drive that's
    // gone, with the window waiting too.
    if config.config_version < CONFIG_VERSION {
        // One on a drive that isn't there now gets its turn once it is.
        if fix_prefix_paths(&mut config) {
            config.config_version = CONFIG_VERSION;
        }
    }
    Ok(config)
}

/// Saves a config that an earlier version wrote in today's shape, so it's
/// brought there once instead of on every read. Best-effort.
pub fn save_migrated(app: &AppHandle) {
    let version = |raw: String| {
        let config: Value = serde_json::from_str(&raw).ok()?;
        Some(config.get("config_version").and_then(Value::as_u64))
    };
    let written = config_file_path(app)
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(version);
    let old = written.is_some_and(|version| version < Some(CONFIG_VERSION.into()));
    // Else it would be written on every start while a prefix is missing.
    let done = || load_config(app).is_ok_and(|config| config.config_version >= CONFIG_VERSION);
    if old && done() {
        if let Err(e) = edit_config(app, |_| Ok(())) {
            eprintln!("{}", e.localized(crate::locale::Locale::En));
        }
    }
}

/// A Proton compat data folder added before `effective_prefix_path` existed
/// was registered as it is, rather than its `pfx/` — and games set up in it
/// with it. Both are pointed at the actual prefix. Returns whether all of
/// them were there to look at.
fn fix_prefix_paths(config: &mut AppConfig) -> bool {
    let mut seen = HashSet::new();
    let mut all_there = true;
    let mut fix = |path: &mut PathBuf| {
        *path = effective_prefix_path(path);
        all_there &= !fs::metadata(path).is_err_and(|e| e.kind() == ErrorKind::NotFound);
    };
    config.prefixes.retain_mut(|prefix| {
        fix(&mut prefix.path);
        seen.insert(prefix.path.clone())
    });
    for game in &mut config.games {
        fix(&mut game.prefix_path);
    }
    all_there
}

/// Fills in each game's exe icon path (see `icons::exe_icon_path`). A
/// config from before those files existed still has the icons inline as
/// `data:` URIs: they're moved to files here, and `save_config` leaves the
/// field out from then on. Best-effort throughout, the icons are only
/// cosmetic.
fn load_icons(app: &AppHandle, config: &mut AppConfig) {
    for game in &mut config.games {
        if let Some(data_url) = &game.icon {
            let missing = icons::exe_icon_path(app, game.id).is_ok_and(|path| !path.exists());
            if let (true, Some(png)) = (missing, icons::data_url_png(data_url)) {
                let _ = icons::store_exe_icon(app, game.id, Some(&png));
            }
        }
        game.icon = icons::exe_icon_file(app, game.id);
    }
}

/// The config as written to disk: everything but the games' exe icons,
/// which live in files of their own (see `load_icons`).
pub(crate) fn to_disk_json(config: &AppConfig) -> Result<String, String> {
    let mut value =
        serde_json::to_value(config).map_err(|e| format!("Could not serialize config: {e}"))?;
    let games = value.get_mut("games").and_then(Value::as_array_mut);
    for game in games.into_iter().flatten() {
        if let Some(game) = game.as_object_mut() {
            game.remove("icon");
        }
    }
    serde_json::to_string_pretty(&value).map_err(|e| format!("Could not serialize config: {e}"))
}

/// Brings a config written by an older version into the current shape. The
/// file is rewritten in the new shape on the next save.
///
/// - gamescope and vkBasalt used to live in `performance` as flat
///   `gamescope_*`/`vkbasalt_*` fields; they now have their own `graphics`
///   block.
/// - A game's `overrides` used to be one flat object (`mangohud_enabled`,
///   `gamemode_enabled`, `vkbasalt`, `gamescope`, `proton_options`); it's now
///   split by the same categories as the global settings.
fn migrate(config: &mut Value) {
    let Some(config) = config.as_object_mut() else {
        return;
    };

    if !config.contains_key("graphics") {
        if let Some(performance) = config.get("performance").and_then(Value::as_object) {
            let take = |prefix: &str| -> Map<String, Value> {
                performance
                    .iter()
                    .filter_map(|(k, v)| Some((k.strip_prefix(prefix)?.to_string(), v.clone())))
                    .collect()
            };
            let graphics =
                json!({ "gamescope": take("gamescope_"), "vkbasalt": take("vkbasalt_") });
            config.insert("graphics".to_string(), graphics);
        }
    }

    const LEGACY_OVERRIDE_KEYS: &[&str] = &[
        "mangohud_enabled",
        "gamemode_enabled",
        "vkbasalt",
        "gamescope",
        "proton_options",
    ];
    let games = config.get_mut("games").and_then(Value::as_array_mut);
    for game in games.into_iter().flatten() {
        let Some(overrides) = game.get_mut("overrides") else {
            continue;
        };
        let Some(old) = overrides.as_object() else {
            continue;
        };
        if !LEGACY_OVERRIDE_KEYS.iter().any(|k| old.contains_key(*k)) {
            continue;
        }
        let get = |key: &str| old.get(key).cloned().unwrap_or(Value::Null);
        *overrides = json!({
            "performance": { "gamemode_enabled": get("gamemode_enabled") },
            "graphics": { "gamescope": get("gamescope"), "vkbasalt": get("vkbasalt") },
            "overlay": { "enabled": get("mangohud_enabled") },
            "proton": old.get("proton_options").cloned().unwrap_or_else(|| json!({})),
        });
    }
}

/// Writes the config to a temporary file first and swaps it in with a
/// rename, so a crash or a full disk mid-write never leaves a truncated
/// `config.json` behind — `load_config` refuses to start from one.
///
/// Writes the whole config, so only for one that was read under the config
/// lock; every change goes through `edit_config` or `update_config`.
pub fn save_config(app: &AppHandle, config: &AppConfig) -> Result<(), String> {
    let _lock = lock_config(app)?;
    let path = config_file_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create config directory: {e}"))?;
    }
    static KEPT_COPY: AtomicBool = AtomicBool::new(false);
    if !KEPT_COPY.swap(true, Ordering::Relaxed) {
        keep_copy_before(&path, &app.package_info().version.to_string());
    }
    write_private_file(&path, to_disk_json(config)?.as_bytes())
        .map_err(|e| format!("Could not write config file: {e}"))?;
    if let Some(known) = app.try_state::<ConfigFileStamp>() {
        known.set(FileStamp::of(&path));
    }
    Ok(())
}

/// Replaces a file atomically with one only its owner can read: the config
/// holds the API keys and the GitHub token.
///
/// A link (into a dotfiles folder, say) stays one: what it leads to is
/// replaced.
pub(crate) fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let tmp = path.with_extension("json.tmp");
    let mut file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    // The mode above only counts for a new file, not for one a crash left.
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&tmp, path)
}

/// Takes others' access away from a config an older Laufzeit wrote, or a
/// hand edit left readable: it may not be saved again for a long time.
/// Best-effort: some file systems have no modes.
fn close_to_others(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o077 != 0) {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
}

/// How many `config.json.before-<version>` files are kept.
const KEPT_COPIES: usize = 3;

/// Keeps the config as it is before this version of Laufzeit first writes
/// it. An older version drops the settings it doesn't know when it saves, so
/// going back to one is only without loss with the file it wrote itself.
/// Best-effort.
fn keep_copy_before(path: &Path, version: &str) {
    let copy = path.with_extension(format!("json.before-{version}"));
    if copy.exists() || !path.exists() {
        return;
    }
    // Private like the config itself, before anything is in it.
    let copied = fs::read(path).and_then(|bytes| write_private_file(&copy, &bytes));
    if let Err(e) = copied {
        eprintln!("Could not keep a copy of the config: {e}");
        return;
    }
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    let prefix = format!("{}.before-", name.to_string_lossy());
    let mut copies: Vec<(SystemTime, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    copies.sort_by(|a, b| b.cmp(a));
    for (_, old) in copies.into_iter().skip(KEPT_COPIES) {
        let _ = fs::remove_file(old);
    }
}

/// Changes the config: every change the window or the command line makes.
/// It's applied to the config as it is on disk, under the config lock, so
/// what another process saved since this one last looked stays. When there
/// was such a change, the window is told with `config-changed`.
pub fn edit_config<T>(
    app: &AppHandle,
    change: impl FnOnce(&mut AppConfig) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let _change = begin_change(app)?;
    let state = app.state::<ConfigState>();
    let mut current = state.locked();
    let changed_elsewhere = app
        .try_state::<ConfigFileStamp>()
        .is_some_and(|known| known.get() != FileStamp::of_config(app));
    let mut config = load_config(app)?;
    let result = change(&mut config)?;
    save_config(app, &config)?;
    *current = config;
    drop(current);
    if changed_elsewhere {
        let _ = app.emit("config-changed", ());
    }
    Ok(result)
}

/// Changes the config as it is on disk now, for a change made long after
/// this process read it: the end of a store install, a game's play time.
/// The config lock keeps other processes' changes out meanwhile, and this
/// process's own state is locked before the file is read, so nothing
/// changed here in between is lost either. Unlike `edit_config`, it always
/// tells the window.
pub fn update_config<T>(
    app: &AppHandle,
    change: impl FnOnce(&mut AppConfig) -> Result<T, String>,
) -> Result<T, String> {
    let _change = begin_change(app)?;
    let state = app.state::<ConfigState>();
    let mut current = state.locked();
    let mut config = load_config(app)?;
    let result = change(&mut config)?;
    save_config(app, &config)?;
    *current = config;
    drop(current);
    // What another process changed came in with it too; the window shows
    // that now rather than on its next change.
    let _ = app.emit("config-changed", ());
    Ok(result)
}

/// When and how big `config.json` was, to tell a change by another process
/// (the command line, a `--run` Laufzeit) from this process's own writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileStamp {
    modified: SystemTime,
    len: u64,
}

impl FileStamp {
    fn of_config(app: &AppHandle) -> Option<Self> {
        Self::of(&config_file_path(app).ok()?)
    }

    pub(crate) fn of(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        Some(Self {
            modified: metadata.modified().ok()?,
            len: metadata.len(),
        })
    }
}

/// `config.json` as this process last read or wrote it.
#[derive(Default)]
pub struct ConfigFileStamp(Mutex<Option<FileStamp>>);

impl ConfigFileStamp {
    /// `config.json` as it is now: taken before it's read, so a change by
    /// another process right after that is noticed.
    pub fn now(app: &AppHandle) -> Self {
        Self(Mutex::new(FileStamp::of_config(app)))
    }

    fn get(&self) -> Option<FileStamp> {
        *self.0.locked()
    }

    fn set(&self, stamp: Option<FileStamp>) {
        *self.0.locked() = stamp;
    }
}

/// How often the window's process looks for changes to `config.json`.
const WATCH_INTERVAL: Duration = Duration::from_millis(500);

/// Picks up changes another process makes to `config.json` — the command
/// line adding a game, say — while the window is open, and tells the
/// frontend with `config-changed`. Without this, the window's next save would
/// write its older copy over them.
///
/// A file that can't be read (a hand edit in progress) is skipped until it
/// changes again; the window keeps what it has.
pub fn watch_config_file(app: &AppHandle) {
    let Ok(path) = config_file_path(app) else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(WATCH_INTERVAL);
        let known = app.state::<ConfigFileStamp>();
        let current = FileStamp::of(&path);
        if current == known.get() {
            continue;
        }
        let loaded = load_config(&app);
        // In the same order as `save_config` takes them: the config, then
        // the stamp.
        let state = app.state::<ConfigState>();
        let mut config = state.locked();
        // Checked again while no save of this process's own can happen: one
        // since the check above already took the file as it is now, and a
        // file that changed once more is read again on the next round.
        let now = FileStamp::of(&path);
        if now == known.get() || now != current {
            continue;
        }
        known.set(current);
        if let Ok(loaded) = loaded {
            *config = loaded;
            drop(config);
            let _ = app.emit("config-changed", ());
        }
    });
}

#[cfg(test)]
mod tests;
