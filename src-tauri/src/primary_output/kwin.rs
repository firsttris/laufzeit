//! KWin on Wayland: KWin sets the Xwayland primary output to Plasma's own
//! primary again on every RandR change (`XrandrEventFilter` in KWin's
//! `src/xwayland/xwayland.cpp`), so switching it doesn't hold there. Instead,
//! while games run, KWin puts their windows on the monitor:
//!
//! - A window rule ("Screen: Force" for `*.exe` and `steam_app_*` windows) in
//!   `kwinrulesrc`. KWin applies it when it first places a window, before
//!   it's shown (`WindowRules::checkOutput` in `src/rules.cpp`), and keeps the
//!   game from moving itself back to Wine's primary when it goes fullscreen.
//!   A rule names the monitor by its place in Plasma's monitor order, read
//!   from `kscreen-doctor -j`; without it (in the Flatpak, say) there's none.
//! - A KWin script that moves a game's windows there once they're shown, and
//!   again when one goes fullscreen: where the rule didn't apply, the game
//!   still ends up on the monitor, after showing on the primary for a moment.
//!
//! KWin then makes a fullscreen window fill that monitor. Plasma's primary
//! monitor and its panels stay as they are. Works the same with Wine's X11
//! and Wayland drivers, as long as the monitors have the same resolution
//! (Wine still thinks it's on its primary one).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The script's name in KWin. One at a time: a later launch replaces it.
const PLUGIN: &str = "laufzeit-launch-monitor";

/// How many running games the loaded script is for.
static GAMES: Mutex<usize> = Mutex::new(0);

/// The `kwinrulesrc` Laufzeit's window rule is in, while it is.
static RULES_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The rule's group in `kwinrulesrc`. One at a time, like the script.
const RULE: &str = "laufzeit-launch-monitor";

/// The windows the rule is for, matched against "<name> <class>" (as the
/// script's `isGame`): Wine names a window's class after the exe, Proton
/// after the Steam app id. No backslashes: KConfig would read them as
/// escapes.
const RULE_WINDOWS: &str = "(?i)[.]exe( |$)|(^| )steam_app_";

/// Where the window rule goes, and for which monitor.
pub(super) struct RulePlacement {
    /// The user's `kwinrulesrc`.
    pub file: PathBuf,
    /// The monitor's place in Plasma's monitor order, as KWin's rules count.
    pub screen: usize,
}

/// The bus connection owning `owner_name()` while this process's script is
/// loaded. Another Laufzeit (a Steam shortcut's `--run` is a process of its
/// own) then leaves the script alone at its start, and doesn't load its own.
static OWNER: Mutex<Option<zbus::Connection>> = Mutex::new(None);

/// Below the app ID: a Flatpak may own those names.
fn owner_name() -> String {
    let app_id =
        crate::host_env::flatpak_id().unwrap_or_else(|| "io.github.firsttris.Laufzeit".into());
    format!("{app_id}.LaunchMonitor")
}

/// Takes `owner_name()` for this process. `None` if another one holds it.
fn hold_owner_name() -> Option<()> {
    let builder = zbus::connection::Builder::session()
        .name(owner_name())
        .replace_existing_names(false)
        .allow_name_replacements(false);
    let connection = zbus::block_on(builder.build()).ok()?;
    *OWNER.lock().unwrap_or_else(|e| e.into_inner()) = Some(connection);
    Some(())
}

fn release_owner_name() {
    let owner = OWNER.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(connection) = owner {
        let _ = zbus::block_on(connection.release_name(owner_name()));
    }
}

/// Whether a Laufzeit process (this one or another) holds the script.
/// `true` if that can't be told, so nothing is unloaded on a guess.
fn owner_running() -> bool {
    zbus::block_on(async {
        let connection = zbus::Connection::session().await?;
        let dbus = zbus::fdo::DBusProxy::new(&connection).await?;
        let name = zbus::names::BusName::try_from(owner_name())?;
        dbus.name_has_owner(name).await
    })
    .unwrap_or(true)
}

/// The KWin script for moving windows to the first of `targets` (a monitor's
/// connector name, e.g. `DP-2`, or its model) that KWin knows.
pub(super) fn script(targets: &[String]) -> String {
    let targets = serde_json::to_string(targets).unwrap_or_else(|_| "[]".into());
    format!(
        r#"// Written by Laufzeit while games run: moves them to the monitor Laufzeit is on.
const targets = {targets};

function target() {{
    const outputs = workspace.screens;
    for (const wanted of targets) {{
        const output = outputs.find(o => o.name === wanted)
            || outputs.find(o => o.model === wanted);
        if (output) {{
            return output;
        }}
    }}
    return null;
}}

// Wine names a window's class after the exe (game.exe), Proton after the
// Steam app id (steam_app_…).
function isGame(window) {{
    const cls = String(window.resourceClass || "").toLowerCase();
    const name = String(window.resourceName || "").toLowerCase();
    return cls.endsWith(".exe") || name.endsWith(".exe") || cls.startsWith("steam_app_");
}}

function move(window) {{
    const output = target();
    if (output && !(window.output && window.output.name === output.name)) {{
        workspace.sendClientToScreen(window, output);
    }}
}}

workspace.windowAdded.connect(function (window) {{
    if (!isGame(window)) {{
        return;
    }}
    move(window);
    // A game that goes fullscreen later may first have put itself on Wine's
    // primary monitor.
    window.fullScreenChanged.connect(function () {{
        if (window.fullScreen) {{
            move(window);
        }}
    }});
}});
"#
    )
}

/// One launch's part, ended when dropped: the script is unloaded once the
/// last game it was loaded for exits.
pub(super) struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        let mut games = GAMES.lock().unwrap_or_else(|e| e.into_inner());
        *games = games.saturating_sub(1);
        if *games == 0 {
            let _ = unload();
            remove_rule();
            release_owner_name();
        }
    }
}

/// Loads the script for `targets`, written to `dir` (a path KWin can read:
/// in a Flatpak, the app's directories under `~/.var/app` are the same on the
/// host), and, with a `rule`, adds the window rule. `None` if KWin isn't
/// there or refused the script; the rule only comes with the script.
pub(super) fn move_game_windows(
    dir: &Path,
    targets: &[String],
    rule: Option<RulePlacement>,
) -> Option<Guard> {
    let mut games = GAMES.lock().unwrap_or_else(|e| e.into_inner());
    if *games == 0 {
        hold_owner_name()?;
    }
    let loaded = load_script(dir, targets, *games > 0);
    if loaded.is_none() && *games == 0 {
        release_owner_name();
    }
    loaded?;
    *games += 1;
    // A later launch's monitor wins, as for the script. A rule that can't
    // be written leaves the script to do it alone.
    match rule {
        Some(rule) => add_rule(&rule),
        None => remove_rule(),
    }
    Some(Guard)
}

/// Writes the window rule into `rule.file` and has KWin read it.
fn add_rule(rule: &RulePlacement) {
    let text = fs::read_to_string(&rule.file).unwrap_or_default();
    let mut file = RULES_FILE.lock().unwrap_or_else(|e| e.into_inner());
    // A rule from an earlier launch in another file (HOME changed, say).
    // The same file keeps its entry until written: a rule that couldn't be
    // replaced still goes when the last game exits.
    if let Some(old) = file.take_if(|old| *old != rule.file) {
        drop_rule_from(&old);
    }
    if write_rules_file(&rule.file, &with_rule(&text, rule.screen)).is_ok() {
        *file = Some(rule.file.clone());
        reconfigure();
    }
}

/// Takes the window rule out again, if this process wrote one.
fn remove_rule() {
    let file = RULES_FILE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(file) = file {
        drop_rule_from(&file);
    }
}

/// Takes the window rule out of `file`, if it's there.
fn drop_rule_from(file: &Path) {
    let Ok(text) = fs::read_to_string(file) else {
        return;
    };
    if let Some(text) = without_rule(&text) {
        if write_rules_file(file, &text).is_ok() {
            reconfigure();
        }
    }
}

/// Replaces `file` with `text` in one step, so KWin and System Settings
/// never read half of it. A symlinked `file` (from a dotfile manager, say)
/// stays one: the file it points to is replaced.
fn write_rules_file(file: &Path, text: &str) -> std::io::Result<()> {
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let tmp = file.with_extension("laufzeit-tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, &file).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

/// Has KWin read its configuration again, window rules included.
fn reconfigure() {
    let _ = zbus::block_on(async {
        let connection = zbus::Connection::session().await?;
        connection
            .call_method(
                Some("org.kde.KWin"),
                "/KWin",
                Some("org.kde.KWin"),
                "reconfigure",
                &(),
            )
            .await
    });
}

/// A `kwinrulesrc` split into its groups: the lines before the first group,
/// then each group's name with its lines (the header not included).
fn groups(text: &str) -> (Vec<&str>, Vec<(&str, Vec<&str>)>) {
    let mut head = Vec::new();
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            groups.push((name, Vec::new()));
        } else if let Some((_, lines)) = groups.last_mut() {
            lines.push(line);
        } else {
            head.push(line);
        }
    }
    (head, groups)
}

/// The value of `key` in `general`'s lines.
fn general_value<'a>(general: &[&'a str], key: &str) -> Option<&'a str> {
    general.iter().find_map(|line| {
        let (k, value) = line.split_once('=')?;
        (k.trim() == key).then_some(value)
    })
}

/// The rule groups `[General]` lists, in order: its `rules=`, or, as KWin
/// reads a file from before that (`RuleBookSettings::usrRead`), the groups
/// `1` to `count=` while `rules=` lists none.
fn rule_list(general: &[&str]) -> Vec<String> {
    let ids: Vec<String> = general_value(general, "rules")
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if !ids.is_empty() {
        return ids;
    }
    let count = general_value(general, "count")
        .and_then(|count| count.trim().parse::<usize>().ok())
        .unwrap_or(0);
    (1..=count).map(|id| id.to_string()).collect()
}

/// `general`'s lines with `rules=` set to `ids` (and the legacy `count=`,
/// where there is one, to match).
fn set_rule_list(general: &[&str], ids: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut has_rules = false;
    for line in general {
        match line.split_once('=').map(|(key, _)| key.trim()) {
            Some("rules") => {
                has_rules = true;
                lines.push(format!("rules={}", ids.join(",")));
            }
            Some("count") => lines.push(format!("count={}", ids.len())),
            _ => lines.push(line.to_string()),
        }
    }
    if !has_rules {
        // Before a trailing blank line, so the next group stays apart.
        let at = lines
            .iter()
            .rposition(|line| !line.trim().is_empty())
            .map_or(0, |i| i + 1);
        lines.insert(at, format!("rules={}", ids.join(",")));
    }
    lines
}

/// The file again, as KConfig writes it: one blank line between groups, so
/// taking a group out leaves the others as they were.
fn render(head: &[&str], groups: &[(String, Vec<String>)]) -> String {
    fn trimmed(mut lines: Vec<&str>) -> Vec<&str> {
        while lines.last().is_some_and(|line| line.trim().is_empty()) {
            lines.pop();
        }
        lines
    }
    let mut blocks: Vec<String> = Vec::new();
    let head = trimmed(head.to_vec());
    if !head.is_empty() {
        blocks.push(head.join("\n"));
    }
    for (name, lines) in groups {
        let lines = trimmed(lines.iter().map(String::as_str).collect());
        let mut block = format!("[{name}]");
        for line in lines {
            block.push('\n');
            block.push_str(line);
        }
        blocks.push(block);
    }
    let mut out = blocks.join("\n\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// `text` (a `kwinrulesrc`) with Laufzeit's rule for `screen`, first in the
/// list so it wins over the user's own rules for these windows while games
/// run. Every other group and line stays as it is.
pub(super) fn with_rule(text: &str, screen: usize) -> String {
    let (head, groups) = groups(text);
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut has_general = false;
    for (name, lines) in &groups {
        if *name == RULE {
            continue;
        }
        if *name == "General" {
            has_general = true;
            let mut ids = rule_list(lines);
            ids.retain(|id| id != RULE);
            ids.insert(0, RULE.to_string());
            out.push((name.to_string(), set_rule_list(lines, &ids)));
        } else {
            out.push((
                name.to_string(),
                lines.iter().map(|l| l.to_string()).collect(),
            ));
        }
    }
    if !has_general {
        out.insert(0, ("General".into(), vec![format!("rules={RULE}")]));
    }
    out.push((
        RULE.into(),
        vec![
            "Description=Laufzeit: games on the monitor Laufzeit is on".into(),
            format!("screen={screen}"),
            "screenrule=2".into(),
            format!("wmclass={RULE_WINDOWS}"),
            "wmclasscomplete=true".into(),
            "wmclassmatch=3".into(),
        ],
    ));
    render(&head, &out)
}

/// `text` (a `kwinrulesrc`) without Laufzeit's rule; `None` if it has none.
pub(super) fn without_rule(text: &str) -> Option<String> {
    let (head, groups) = groups(text);
    let listed = groups
        .iter()
        .any(|(name, lines)| *name == "General" && rule_list(lines).iter().any(|id| id == RULE));
    if !listed && !groups.iter().any(|(name, _)| *name == RULE) {
        return None;
    }
    let out: Vec<(String, Vec<String>)> = groups
        .iter()
        .filter(|(name, _)| *name != RULE)
        .map(|(name, lines)| {
            let lines = if *name == "General" {
                let mut ids = rule_list(lines);
                ids.retain(|id| id != RULE);
                set_rule_list(lines, &ids)
            } else {
                lines.iter().map(|l| l.to_string()).collect()
            };
            (name.to_string(), lines)
        })
        .collect();
    Some(render(&head, &out))
}

/// The place of the first of `targets` (connector names, e.g. `DP-2`) in
/// Plasma's monitor order, from `kscreen-doctor -j`: the enabled monitors
/// by priority, as KWin's rules count them (`Workspace::outputOrder`).
pub(super) fn screen_index(kscreen_json: &str, targets: &[String]) -> Option<usize> {
    let config: serde_json::Value = serde_json::from_str(kscreen_json).ok()?;
    let mut outputs: Vec<(u64, &str)> = config
        .get("outputs")?
        .as_array()?
        .iter()
        .filter(|o| o.get("enabled").and_then(|e| e.as_bool()) == Some(true))
        .filter_map(|o| {
            let name = o.get("name")?.as_str()?;
            let priority = o.get("priority")?.as_u64().filter(|p| *p > 0)?;
            Some((priority, name))
        })
        .collect();
    outputs.sort_by_key(|(priority, _)| *priority);
    targets
        .iter()
        .find_map(|target| outputs.iter().position(|(_, name)| name == target))
}

/// Writes the script and loads it, replacing a loaded one if `replace`.
fn load_script(dir: &Path, targets: &[String], replace: bool) -> Option<()> {
    fs::create_dir_all(dir).ok()?;
    let path = dir.join(format!("{PLUGIN}.js"));
    fs::write(&path, script(targets)).ok()?;
    // A later launch's monitor wins, for the windows still to come.
    if replace {
        let _ = unload();
    }
    // On a refusal the running games keep their guards, and so their count:
    // the last of them unloads whatever is loaded by then.
    load(&path)
}

fn load(path: &Path) -> Option<()> {
    let path = path.to_str()?.to_owned();
    zbus::block_on(async {
        let connection = zbus::Connection::session().await.ok()?;
        let id: i32 = connection
            .call_method(
                Some("org.kde.KWin"),
                "/Scripting",
                Some("org.kde.kwin.Scripting"),
                "loadScript",
                &(path, PLUGIN),
            )
            .await
            .ok()?
            .body()
            .deserialize()
            .ok()?;
        if id < 0 {
            return None;
        }
        connection
            .call_method(
                Some("org.kde.KWin"),
                format!("/Scripting/Script{id}").as_str(),
                Some("org.kde.kwin.Script"),
                "run",
                &(),
            )
            .await
            .ok()?;
        Some(())
    })
}

fn unload() -> Option<()> {
    zbus::block_on(async {
        let connection = zbus::Connection::session().await.ok()?;
        connection
            .call_method(
                Some("org.kde.KWin"),
                "/Scripting",
                Some("org.kde.kwin.Scripting"),
                "unloadScript",
                &PLUGIN,
            )
            .await
            .ok()?;
        Some(())
    })
}

/// Unloads a script, and takes out a window rule from `rules_file`, that a
/// crashed Laufzeit left behind, at start: ones no running Laufzeit holds.
pub fn unload_leftover(rules_file: Option<&Path>) {
    if !owner_running() {
        let _ = unload();
        if let Some(file) = rules_file {
            drop_rule_from(file);
        }
    }
}
