//! Why a game didn't start, read from its log: the handful of causes that
//! have a clear message and a known way out. Anything else stays the exit
//! status it was; a wrong explanation is worse than none.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use crate::error::AppError;

/// A game that ran longer than this did start; what's in its log from then
/// isn't why it ended.
const START_LIMIT: Duration = Duration::from_secs(3 * 60);
const MAX_LOG_BYTES: u64 = 4 * 1024 * 1024;

/// The debug channels the causes are read from. All others stay off, as
/// they cost performance; these only speak up when something is missing.
pub const WINEDEBUG: &str = "-all,err+module,err+mscoree";

/// What Proton gets by default.
const PROTON_DEBUG: [(&str, &str); 3] = [
    ("WINEDEBUG", WINEDEBUG),
    ("DXVK_LOG_LEVEL", "error"),
    ("DXVK_LOG_PATH", "none"),
];

/// The same for Proton, which turns off DXVK's messages too. No log files,
/// which DXVK would put next to the game.
pub fn proton_debug_env(inherited: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    // Whoever started Laufzeit with these wants to see something else.
    if ["WINEDEBUG", "PROTON_LOG", "DXVK_LOG_LEVEL"]
        .iter()
        .any(|name| inherited(name))
    {
        return Vec::new();
    }
    PROTON_DEBUG
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .to_vec()
}

/// Leaves Proton's own logging alone when the game's variables turn it on:
/// it only sets what isn't set yet. Values of the user's own stay.
pub fn yield_to_proton_log(env: &mut Vec<(String, String)>) {
    let logging = env
        .iter()
        .any(|(name, value)| name == "PROTON_LOG" && !value.is_empty() && value != "0");
    if logging {
        env.retain(|(name, value)| !PROTON_DEBUG.contains(&(name.as_str(), value.as_str())));
    }
}

/// The winetricks packages with a library, by its name without `.dll`.
fn packages_with(library: &str) -> &'static str {
    let starts = |names: &[&str]| names.iter().any(|name| library.starts_with(name));
    let runtime = ["msvcp", "msvcr", "vcruntime", "mfc", "vcomp", "atl"]
        .iter()
        .find_map(|name| library.strip_prefix(name));
    match runtime {
        Some(version) if version.starts_with("14") => return "vcrun2022",
        Some(version) if version.starts_with("120") => return "vcrun2013",
        Some(version) if version.starts_with("110") => return "vcrun2012",
        Some(version) if version.starts_with("100") => return "vcrun2010",
        Some(version) if version.starts_with("90") => return "vcrun2008",
        Some(version) if version.starts_with("80") => return "vcrun2005",
        _ => {}
    }
    match library {
        "concrt140" | "vccorlib140" | "ucrtbase" => "vcrun2022",
        "d3dcompiler_47" => "d3dcompiler_47",
        "d3dcompiler_43" => "d3dcompiler_43",
        "msvbvm60" => "vb6run",
        "gdiplus" => "gdiplus",
        "openal32" => "openal",
        _ if starts(&["d3dx9_"]) => "d3dx9",
        _ if starts(&["d3dx10"]) => "d3dx10",
        _ if starts(&["d3dx11_"]) => "d3dx11_43",
        _ if starts(&["xinput"]) => "xinput",
        // One is for 32-bit games, the other for 64-bit ones.
        _ if starts(&["xaudio2_", "x3daudio", "xactengine", "xapofx"]) => "xact xact_x64",
        _ if starts(&["physx"]) => "physx",
        _ => "",
    }
}

/// `err:module:import_dll Library X.dll (which is needed by L"…") not found`,
/// as long as Wine then gave up on a program for it: games try libraries
/// they can do without, too, and so does another program in the same log.
fn missing_library(log: &str) -> Option<&str> {
    // `0024:err:module:…`: the thread, which is loading one program.
    let thread = |line: &'_ str| {
        let (start, _) = line.split_once(":err:module:")?;
        Some(start.rsplit(':').next().unwrap_or(start).to_string())
    };
    let gave_up = log.lines().find(|line| {
        line.contains("Importing dlls for ") && line.trim_end().ends_with("status c0000135")
    })?;
    let loading = thread(gave_up);
    log.lines()
        .filter(|line| thread(line) == loading)
        .find_map(|line| {
            let (_, rest) = line.split_once(" Library ")?;
            let (library, rest) = rest.split_once(" (which is needed by ")?;
            rest.trim_end().ends_with(" not found").then_some(library)
        })
}

/// The path in Wine's `wine: '<path>' <problem>`.
fn wine_refused<'a>(log: &'a str, problem: &str) -> Option<&'a str> {
    log.lines().find_map(|line| {
        let (_, rest) = line.split_once("wine: '")?;
        let (path, rest) = rest.split_once('\'')?;
        rest.trim_start().starts_with(problem).then_some(path)
    })
}

/// The cause a log names, if it's one of the known ones.
fn cause_in(log: &str) -> Option<AppError> {
    if let Some(path) = wine_refused(log, "is not owned by you") {
        return Some(AppError::GamePrefixNotOwned { path: path.into() });
    }
    if let Some(path) = wine_refused(log, "is a 32-bit installation") {
        return Some(AppError::GamePrefixNot64 { path: path.into() });
    }
    if log.contains("No space left on device") {
        return Some(AppError::GameDiskFull);
    }
    if let Some(library) = missing_library(log) {
        // The name as the archive has it can be a path, and in any case.
        let name = library.trim_matches('"').to_string();
        let key = name.to_lowercase();
        let packages = packages_with(key.strip_suffix(".dll").unwrap_or(&key)).to_string();
        return Some(if packages.is_empty() {
            AppError::GameFileMissing { library: name }
        } else {
            AppError::GameLibraryMissing {
                library: name,
                packages,
            }
        });
    }
    if log.contains("Wine Mono is not installed") || log.contains("mscoree.dll not found, IL-only")
    {
        return Some(AppError::GameNeedsDotnet);
    }
    let no_vulkan = [
        "Failed to create Vulkan instance",
        "Failed to load vulkan-1 library",
        "DXVK: No adapters found",
        "Failed to initialize DXVK",
    ];
    if no_vulkan.iter().any(|message| log.contains(message)) {
        return Some(AppError::GameNeedsVulkan);
    }
    None
}

/// Why a game that ended with an error after `played` didn't start, or
/// `None` when that can't be told.
pub fn explain(exe: &Path, log: &Path, played: Duration) -> Option<AppError> {
    if !exe.exists() {
        return Some(AppError::GameExeMissing {
            path: exe.display().to_string(),
        });
    }
    if played > START_LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(log)
        .ok()?
        .take(MAX_LOG_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    cause_in(&String::from_utf8_lossy(&bytes))
}

#[cfg(test)]
mod tests;
