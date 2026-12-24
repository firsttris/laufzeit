//! Where a GOG game's cloud saves are on this computer: GOG's settings for
//! the game name the folders, with variables for the Windows ones.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::super::gog::case_insensitive;
use crate::commands::saves::user_profile;

/// One folder of saves, by GOG's name for it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Location {
    name: String,
    location: String,
}

#[derive(Debug, PartialEq)]
pub(super) struct SaveFolder {
    pub(super) name: String,
    pub(super) path: PathBuf,
}

/// The game's id for Galaxy's services, from its `goggame-<id>.info`.
pub(super) fn client_id(info: &str) -> Option<String> {
    let info: serde_json::Value = serde_json::from_str(info).ok()?;
    let id = info.get("clientId")?.as_str()?;
    // It becomes part of an address and of a path.
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| id.to_string())
}

/// GOG's settings for a game, as the Galaxy client reads them. Public.
pub(super) async fn remote_config(client_id: &str) -> Result<String, String> {
    let url = format!(
        "https://remote-config.gog.com/components/galaxy_client/clients/{client_id}?component_version=2.0.45"
    );
    let answer = async {
        crate::http::client()
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await
    };
    answer
        .await
        .map_err(|e| format!("Could not reach GOG: {e}"))
}

/// The folders to sync; none for a game without cloud saves.
pub(super) fn save_folders(
    config: &str,
    client_id: &str,
    prefix: &Path,
    install_dir: &Path,
) -> Result<Vec<SaveFolder>, String> {
    let config: serde_json::Value =
        serde_json::from_str(config).map_err(|e| format!("Could not read GOG's answer: {e}"))?;
    let storage = &config["content"]["Windows"]["cloudStorage"];
    if storage["enabled"].as_bool() != Some(true) {
        return Ok(Vec::new());
    }
    let mut locations: Vec<Location> =
        serde_json::from_value(storage["locations"].clone()).unwrap_or_default();
    if locations.is_empty() {
        locations.push(Location {
            name: "__default".to_string(),
            location: format!(
                "<?APPLICATION_DATA_LOCAL?>/GOG.com/Galaxy/Applications/{client_id}/Storage/Shared/Files"
            ),
        });
    }
    locations
        .into_iter()
        .map(|location| {
            let path = resolve(&location.location, prefix, install_dir)
                .ok_or_else(|| format!("Unknown save folder of the game: {}", location.location))?;
            Ok(SaveFolder {
                name: location.name,
                path,
            })
        })
        .collect()
}

/// `<?SAVED_GAMES?>/My Game` as a folder in the prefix.
fn resolve(location: &str, prefix: &Path, install_dir: &Path) -> Option<PathBuf> {
    let (variable, rest) = location.trim().strip_prefix("<?")?.split_once("?>")?;
    let user = user_profile(&prefix.join("drive_c/users"));
    let base = match variable {
        "INSTALL" => install_dir.to_path_buf(),
        "SAVED_GAMES" => user.join("Saved Games"),
        "DOCUMENTS" => user.join("Documents"),
        "APPLICATION_DATA_LOCAL" => user.join("AppData/Local"),
        "APPLICATION_DATA_LOCAL_LOW" => user.join("AppData/LocalLow"),
        "APPLICATION_DATA_ROAMING" => user.join("AppData/Roaming"),
        _ => return None,
    };
    let parts: Vec<&str> = rest
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    // The whole of `Documents`, or something above it, is no game's folder;
    // syncing it would upload everything in there. Nor is what's left of a
    // variable nobody knows.
    if parts.is_empty()
        || parts
            .iter()
            .any(|p| *p == ".." || p.contains(['%', '<', '$']))
    {
        return None;
    }
    Some(case_insensitive(
        &parts.iter().fold(base, |dir, part| dir.join(part)),
    ))
}
