//! Which graphics card games run on, in a computer with several: a laptop's
//! saving one and its fast one, for example. The drivers mostly pick well by
//! themselves; the setting is for when they don't.

use std::fs;
use std::path::Path;

use serde::Serialize;

/// The kernel's graphics devices.
const DRM_DIR: &str = "/sys/class/drm";

/// The names of PCI devices, where distributions keep them.
const PCI_IDS: &[&str] = &[
    "/usr/share/hwdata/pci.ids",
    "/usr/share/misc/pci.ids",
    "/run/host/usr/share/hwdata/pci.ids",
    "/run/host/usr/share/misc/pci.ids",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GraphicsCard {
    /// Its PCI address, e.g. `0000:03:00.0`.
    pub id: String,
    pub name: String,
    /// NVIDIA's own driver runs it, which is told in other ways than Mesa.
    pub nvidia: bool,
}

impl GraphicsCard {
    /// Makes OpenGL and Vulkan use this card. For Vulkan it's the only one a
    /// game sees: DXVK would otherwise take the fastest.
    pub(crate) fn env(&self) -> Vec<(String, String)> {
        let vars = if self.nvidia {
            vec![
                ("__NV_PRIME_RENDER_OFFLOAD", "1".to_string()),
                ("__GLX_VENDOR_LIBRARY_NAME", "nvidia".to_string()),
                ("__VK_LAYER_NV_optimus", "NVIDIA_only".to_string()),
            ]
        } else {
            let tag = format!("pci-{}", self.id.replace([':', '.'], "_"));
            vec![
                ("DRI_PRIME", tag),
                ("MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE", "1".into()),
            ]
        };
        vars.into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect()
    }
}

/// The graphics cards in the computer.
#[tauri::command(async)]
pub fn list_graphics_cards() -> Vec<GraphicsCard> {
    let names = PCI_IDS.iter().find_map(|path| fs::read(path).ok());
    let names = names.map(|raw| String::from_utf8_lossy(&raw).into_owned());
    cards_in(Path::new(DRM_DIR), &names.unwrap_or_default())
}

fn cards_in(drm: &Path, pci_ids: &str) -> Vec<GraphicsCard> {
    let entries = fs::read_dir(drm).into_iter().flatten().flatten();
    let mut cards: Vec<GraphicsCard> = entries
        // `card0`, not its outputs (`card0-DP-1`).
        .filter(|entry| {
            let name = entry.file_name();
            let number = name.to_str().and_then(|name| name.strip_prefix("card"));
            number.is_some_and(|number| number.parse::<u32>().is_ok())
        })
        .filter_map(|entry| {
            let device = entry.path().join("device");
            let id = fs::canonicalize(&device).ok()?;
            let hex = |file: &str| {
                let id = fs::read_to_string(device.join(file)).ok()?;
                Some(id.trim().trim_start_matches("0x").to_lowercase())
            };
            let (vendor, model) = (hex("vendor")?, hex("device")?);
            let driver = fs::canonicalize(device.join("driver")).ok();
            Some(GraphicsCard {
                id: id.file_name()?.to_str()?.to_string(),
                name: card_name(pci_ids, &vendor, &model),
                nvidia: driver.is_some_and(|driver| driver.ends_with("nvidia")),
            })
        })
        .collect();
    cards.sort_by(|a, b| a.id.cmp(&b.id));
    cards
}

/// `AMD Navi 21 [Radeon RX 6800]`, or the bare ids when they aren't listed.
fn card_name(pci_ids: &str, vendor: &str, model: &str) -> String {
    let maker = match vendor {
        "1002" => "AMD",
        "10de" => "NVIDIA",
        "8086" => "Intel",
        other => other,
    };
    // A vendor's models follow it, indented by one tab.
    let listed = pci_ids
        .lines()
        .skip_while(|line| !line.starts_with(&format!("{vendor}  ")))
        .skip(1)
        .take_while(|line| line.starts_with('\t') || line.starts_with('#'))
        .find_map(|line| line.strip_prefix(&format!("\t{model}  ")));
    match listed {
        Some(name) => format!("{maker} {}", name.trim()),
        None => format!("{maker} ({vendor}:{model})"),
    }
}

#[cfg(test)]
mod tests;
