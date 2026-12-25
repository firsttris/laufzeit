//! The parts of a `.desktop` file: where it goes, how Laufzeit is started
//! from it, and how its values are written.

use std::fs;
use std::path::{Path, PathBuf};

use crate::env::Env;
use crate::host_env::host_data_home;

/// The user's Desktop folder, honoring a localized `XDG_DESKTOP_DIR` (e.g.
/// "Schreibtisch" on a German system) if `~/.config/user-dirs.dirs` sets one,
/// falling back to `~/Desktop`.
pub(super) fn desktop_directory(env: Env) -> Result<PathBuf, String> {
    let home = env("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME is not set".to_string())?;

    if let Ok(contents) = fs::read_to_string(home.join(".config/user-dirs.dirs")) {
        for line in contents.lines() {
            if let Some(value) = line.trim().strip_prefix("XDG_DESKTOP_DIR=") {
                let value = value
                    .trim_matches('"')
                    .replace("$HOME", &home.to_string_lossy());
                return Ok(PathBuf::from(value));
            }
        }
    }

    Ok(home.join("Desktop"))
}

/// The user's XDG applications directory (`$XDG_DATA_HOME/applications`,
/// falling back to `~/.local/share/applications`; the host's in a Flatpak,
/// see `host_data_home`) — where a `.desktop` file needs to live for the
/// desktop environment's start menu / app launcher to pick it up, as opposed
/// to `desktop_directory` for an icon on the Desktop.
pub(super) fn applications_directory(env: Env) -> Result<PathBuf, String> {
    host_data_home(env)
        .map(|data_home| data_home.join("applications"))
        .ok_or_else(|| "HOME is not set".to_string())
}

/// Keeps a filename safe across filesystems by replacing anything but
/// alphanumerics, spaces, dashes and underscores.
pub(super) fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "game".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Resolves the path a `.desktop` shortcut should point to. When running from
/// an AppImage, `current_exe()` returns a path inside a temporary FUSE mount
/// (`/tmp/.mount_XXXXXX/...`) that's torn down when the process exits and
/// re-randomized on every launch — useless for a persistent shortcut.
/// AppImages set `APPIMAGE` to the real `.AppImage` file's path exactly for
/// cases like this, so that's preferred when present — unless it's of another
/// program Laufzeit was started from, a terminal or launcher that is an
/// AppImage and passes its variables on.
pub(crate) fn own_executable_path(env: Env) -> Result<PathBuf, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Could not resolve own executable path: {e}"))?;
    Ok(own_appimage(env, &exe).unwrap_or(exe))
}

/// The AppImage that `exe` runs from. `APPDIR` is where one is mounted.
pub(super) fn own_appimage(env: Env, exe: &Path) -> Option<PathBuf> {
    let appimage = env("APPIMAGE").map(PathBuf::from)?;
    let foreign = env("APPDIR").map(PathBuf::from).is_some_and(|mounted| {
        let mounted = mounted.canonicalize().unwrap_or(mounted);
        !exe.starts_with(mounted)
    });
    (!foreign).then_some(appimage)
}

/// How a shortcut (desktop, start menu, "Open with", Steam) starts Laufzeit.
pub(crate) struct OwnLaunch {
    pub program: PathBuf,
    /// Arguments before Laufzeit's own (`--launch <id>` and the like).
    pub args: Vec<String>,
    /// The folder Steam starts the program in.
    pub start_dir: PathBuf,
}

/// `OwnLaunch` for this build. Natively its own executable (see
/// `own_executable_path`). In a Flatpak `flatpak run <app ID>`, as Lutris,
/// Bottles, Faugus and Heroic write theirs: `/app/bin/laufzeit` doesn't exist
/// on the host.
pub(crate) fn own_launch(env: Env) -> Result<OwnLaunch, String> {
    if let Some(id) = env("FLATPAK_ID").and_then(|id| id.into_string().ok()) {
        if !id.is_empty() {
            let home = env("HOME")
                .map(PathBuf::from)
                .ok_or_else(|| "HOME is not set".to_string())?;
            return Ok(OwnLaunch {
                program: PathBuf::from("flatpak"),
                args: vec!["run".to_string(), id],
                start_dir: home,
            });
        }
    }
    let program = own_executable_path(env)?;
    let start_dir = program.parent().unwrap_or(&program).to_path_buf();
    Ok(OwnLaunch {
        program,
        args: Vec::new(),
        start_dir,
    })
}

/// The start of an `Exec=` line for `launch`: the program and its arguments,
/// each quoted (see `desktop_exec_arg`). Laufzeit's own arguments follow.
pub(super) fn desktop_exec_prefix(launch: &OwnLaunch) -> String {
    std::iter::once(desktop_exec_arg(&launch.program))
        .chain(
            launch
                .args
                .iter()
                .map(|arg| desktop_exec_arg(Path::new(arg))),
        )
        .collect::<Vec<_>>()
        .join(" ")
}

/// Escapes a value for a `.desktop` file: a backslash starts an escape
/// sequence there, and a line break would end the entry — e.g. a game name
/// pasted with a trailing newline.
pub(super) fn desktop_string(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            '\\' => "\\\\".to_string(),
            c if c.is_control() => " ".to_string(),
            c => c.to_string(),
        })
        .collect()
}

/// Quotes a path as one argument of an `Exec=` line, per the Desktop Entry
/// spec: inside the quotes, `"`, `` ` ``, `$` and `\` take a backslash; the
/// whole line is then a string value, whose own escaping doubles every
/// backslash; and a literal `%` is `%%`, since `%` starts a field code.
pub(super) fn desktop_exec_arg(path: &Path) -> String {
    let mut quoted = String::from("\"");
    for c in path.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            c if c.is_control() => quoted.push(' '),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}
