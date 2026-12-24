//! Game discs as images (`.iso`): mounting one through udisks, which needs no
//! root, and finding the installer on it.

use std::fs;
use std::path::{Path, PathBuf};

use crate::host_env::{host_std_command, is_flatpak};
use crate::udisks::LoopMount;

pub(crate) fn is_disc_image(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("iso"))
}

/// A disc image mounted read-only through udisks, which needs no root. It's
/// unmounted and its loop device removed again when dropped.
pub(crate) struct Disc {
    pub(crate) mount_point: PathBuf,
    backend: DiscBackend,
}

enum DiscBackend {
    /// Natively, through `udisksctl`.
    Udisksctl { loop_device: String },
    /// In a Flatpak, which has no `udisksctl`: UDisks2 over D-Bus (the
    /// `LoopMount` cleans up itself).
    DBus(#[allow(dead_code)] LoopMount),
}

impl Disc {
    pub(crate) fn mount(image: &Path) -> Result<Disc, String> {
        if is_flatpak() {
            let mount = LoopMount::new(image)?;
            return Ok(Disc {
                mount_point: mount.mount_point.clone(),
                backend: DiscBackend::DBus(mount),
            });
        }
        let output = udisksctl(&[
            "loop-setup",
            "--read-only",
            "--file",
            &image.to_string_lossy(),
        ])?;
        let loop_device = parse_loop_device(&output)
            .ok_or_else(|| format!("udisksctl didn't name a loop device: {output}"))?;
        let mut disc = Disc {
            mount_point: PathBuf::new(),
            backend: DiscBackend::Udisksctl {
                loop_device: loop_device.clone(),
            },
        };
        // A desktop may have mounted it on its own already, which makes
        // this fail; where it's mounted is read from the mount table.
        let mounted = udisksctl(&["mount", "--block-device", &loop_device]);
        let mounts = fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        disc.mount_point = mount_point_of(&mounts, &loop_device).ok_or_else(|| {
            format!(
                "Could not mount {}: {}",
                image.display(),
                mounted.err().unwrap_or_default()
            )
        })?;
        Ok(disc)
    }
}

impl Drop for Disc {
    fn drop(&mut self) {
        if let DiscBackend::Udisksctl { loop_device } = &self.backend {
            let _ = udisksctl(&["unmount", "--block-device", loop_device]);
            let _ = udisksctl(&["loop-delete", "--block-device", loop_device]);
        }
    }
}

/// Runs `udisksctl` without asking for a password, returning its output.
/// With the host's environment (see `host_env`): under the AppImage's
/// `LD_LIBRARY_PATH` it loads the bundled GLib, older than the system's
/// libudisks2 needs, and dies with "undefined symbol".
fn udisksctl(args: &[&str]) -> Result<String, String> {
    let output = host_std_command("udisksctl")
        .args(args)
        .arg("--no-user-interaction")
        .output()
        .map_err(|e| {
            format!(
                "Mounting a disc image needs udisksctl (udisks2): {e}. Without it, extract the \
                 image instead (e.g. `7z x game.iso -ogame`) and pass the installer in it."
            )
        })?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if output.status.success() {
        Ok(text(&output.stdout))
    } else {
        Err(text(&output.stderr))
    }
}

/// The device in udisksctl's "Mapped file game.iso as /dev/loop0."
fn parse_loop_device(output: &str) -> Option<String> {
    let (_, device) = output.rsplit_once(" as ")?;
    let device = device.trim().trim_end_matches('.');
    device.starts_with("/dev/").then(|| device.to_string())
}

/// Where `device` is mounted, from a mount table such as /proc/self/mounts,
/// in which a space in a path is written `\040`.
fn mount_point_of(mounts: &str, device: &str) -> Option<PathBuf> {
    mounts.lines().find_map(|line| {
        let mut fields = line.split(' ');
        (fields.next()? == device).then_some(())?;
        let point = fields.next()?;
        Some(PathBuf::from(unescape_mount_field(point)))
    })
}

fn unescape_mount_field(field: &str) -> String {
    let mut out = String::new();
    let mut rest = field;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let code = rest.get(at + 1..at + 4);
        match code.and_then(|code| u8::from_str_radix(code, 8).ok()) {
            Some(byte) => {
                out.push(byte as char);
                rest = &rest[at + 4..];
            }
            None => {
                out.push('\\');
                rest = &rest[at + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The installer to run on a mounted disc: `setup` if given, else the
/// program autorun.inf starts, else a setup.exe or install.exe at the top.
/// A disc's file names may be in any case.
pub(crate) fn disc_installer(root: &Path, setup: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(setup) = setup {
        return find_ignoring_case(root, &setup.to_string_lossy())
            .ok_or_else(|| format!("No {} on the disc", setup.display()));
    }
    let autorun = find_ignoring_case(root, "autorun.inf")
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| autorun_program(&String::from_utf8_lossy(&bytes)))
        .and_then(|program| find_ignoring_case(root, &program));
    if let Some(program) = autorun {
        return Ok(program);
    }
    ["setup.exe", "install.exe"]
        .iter()
        .find_map(|name| find_ignoring_case(root, name))
        .ok_or_else(|| {
            let exes: Vec<String> = fs::read_dir(root)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.to_lowercase().ends_with(".exe"))
                .collect();
            format!(
                "Found no installer on the disc. Programs at its top: {}",
                if exes.is_empty() {
                    "none".to_string()
                } else {
                    exes.join(", ")
                }
            )
        })
}

/// The program an autorun.inf's `[autorun]` section starts with `open=` (or
/// `shellexecute=`), without its arguments, as a path with `/`.
fn autorun_program(inf: &str) -> Option<String> {
    let mut in_autorun = false;
    for line in inf.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_autorun = line.eq_ignore_ascii_case("[autorun]");
            continue;
        }
        if !in_autorun || line.starts_with(';') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if !(key.eq_ignore_ascii_case("open") || key.eq_ignore_ascii_case("shellexecute")) {
            continue;
        }
        let value = value.trim();
        let program = match value.strip_prefix('"') {
            Some(quoted) => quoted.split('"').next()?,
            None => value.split_whitespace().next()?,
        };
        let program = program.replace('\\', "/");
        let program = program.trim_start_matches("./").trim_start_matches('/');
        if !program.is_empty() {
            return Some(program.to_string());
        }
    }
    None
}

/// `relative` under `root`, each part of it matched ignoring case.
fn find_ignoring_case(root: &Path, relative: &str) -> Option<PathBuf> {
    let mut path = root.to_path_buf();
    for part in relative.split(['/', '\\']).filter(|p| !p.is_empty()) {
        let exact = path.join(part);
        path = if exact.exists() {
            exact
        } else {
            fs::read_dir(&path)
                .ok()?
                .flatten()
                .find(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .eq_ignore_ascii_case(part)
                })?
                .path()
        };
    }
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests;
