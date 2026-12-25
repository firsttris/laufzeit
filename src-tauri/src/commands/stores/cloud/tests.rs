use super::gog_paths::{client_id, save_folders};
use super::gogdl_saves::gog_outcome;
use super::legendary_saves::{
    epic_found, epic_has_cloud_saves, epic_save_folder, epic_transferred, reset_epic_saves,
};
use super::*;
use crate::test_util::TestDir;
use serde_json::json;

fn link(app_name: &str) -> StoreLink {
    serde_json::from_value(json!({ "store": "epic", "app_name": app_name })).unwrap()
}

// The logs as Legendary's `sync_saves` and gogdl's `saves.py` write them.

#[test]
fn reads_what_legendary_found() {
    let cloud_newer = "[cli] INFO: Checking \"Quail\" (Quail)\n\
        [cli] INFO: Cloud save for \"Quail\" is newer:\n\
        [cli] INFO: - Cloud save date: 2026-10-18 08:30:00\n\
        [cli] INFO: - Local save date: N/A\n\
        [cli] INFO: Save game downloading is disabled, skipping...\n";
    assert_eq!(
        epic_found(cloud_newer, None),
        Ok((Found::CloudNewer, false))
    );
    let local_newer = "[cli] INFO: Local save for \"Quail\" is newer\n\
        [cli] INFO: - Cloud save date: 2026-10-18 08:30:00\n\
        [cli] INFO: - Local save date: 2026-10-19 08:30:00\n\
        [cli] INFO: Save game uploading is disabled, skipping...\n";
    assert_eq!(epic_found(local_newer, None), Ok((Found::LocalNewer, true)));
    let synced = |iso| crate::commands::import::heroic::seconds(iso).map(|at| at as f64);
    let after = |iso| epic_found(local_newer, synced(iso)).unwrap().0;
    assert_eq!(after("2026-10-18 08:20:00"), Found::Both);
    assert_eq!(after("2026-10-18 08:29:30"), Found::LocalNewer);
    assert_eq!(after("2026-10-18 09:00:00"), Found::LocalNewer);
    let same = "[cli] INFO: Save game for \"Quail\" is up to date, skipping...\n";
    assert_eq!(epic_found(same, None), Ok((Found::Nothing, false)));
    let none = "[cli] INFO: No cloud or local savegame found.\n";
    assert_eq!(epic_found(none, None), Ok((Found::Nothing, false)));
    // Anything it doesn't say isn't taken for fine.
    assert!(epic_found("[cli] INFO: Got 0 remote save game(s)\n", None).is_err());
    assert!(epic_found(
        "[cli] WARNING: Path contains unprocessed variables, …\n",
        None
    )
    .is_err());
}

#[test]
fn reads_how_gogdl_went() {
    let outcome = |log: &str| gog_outcome(log).unwrap();
    assert_eq!(
        outcome("[SAVES] WARNING: Refused to upload files, newer files in the cloud"),
        (Found::CloudNewer, CloudSync::UpToDate)
    );
    assert_eq!(
        outcome("[SAVES] WARNING: Files in conflict force downloading or uploading of files\n[SAVES] INFO: Done"),
        (Found::Both, CloudSync::Conflict)
    );
    assert_eq!(
        outcome("[SAVES] INFO: No files locally, downloading\n[SAVES] INFO: Done").1,
        CloudSync::Downloaded
    );
    assert_eq!(
        outcome("[SAVES] INFO: Uploading files\n[SAVES] INFO: Done").1,
        CloudSync::Uploaded
    );
    assert_eq!(
        outcome("[SAVES] INFO: Nothing to do").1,
        CloudSync::UpToDate
    );
    assert!(gog_outcome(
        "[SAVES] INFO: Uploading files\n[SAVES] ERROR: There was an error uploading a file \n500\n"
    )
    .is_err());
    assert!(gog_outcome("").is_err());
}

#[test]
fn a_new_prefix_knows_of_no_sync() {
    let (old, new) = (TestDir::new("cloud-old"), TestDir::new("cloud-new"));
    let (quail, other) = (link("Quail"), link("Other"));
    write_synced(&old, &quail, BTreeMap::from([("saves".into(), 5.0)])).unwrap();
    write_synced(&old, &other, BTreeMap::from([(String::new(), 7.0)])).unwrap();
    assert_eq!(synced(&old, &quail).get("saves"), Some(&5.0));
    assert_eq!(synced(&old, &other).get(""), Some(&7.0));
    assert!(synced(&new, &quail).is_empty());
}

#[test]
fn makes_legendary_look_for_the_folder_again() {
    let installed = json!({
        "Quail": { "title": "Quail", "save_path": "/old/prefix/x" },
        "Other": { "title": "Other", "save_path": "/keep" },
    });
    let changed = reset_epic_saves(&installed.to_string(), "Quail").unwrap();
    let changed: serde_json::Value = serde_json::from_str(&changed).unwrap();
    assert_eq!(
        changed["Quail"],
        json!({ "title": "Quail", "save_path": null })
    );
    assert_eq!(changed["Other"], installed["Other"]);
    assert!(reset_epic_saves("{}", "Quail").is_none());
}

#[test]
fn knows_which_epic_games_have_cloud_saves() {
    let with = json!({ "metadata": { "customAttributes": {
        "CloudSaveFolder": { "type": "STRING", "value": "{AppData}/Quail/Saves" } } } });
    assert!(epic_has_cloud_saves(&with.to_string()));
    let without = json!({ "metadata": { "customAttributes": {} } });
    assert!(!epic_has_cloud_saves(&without.to_string()));
}

#[test]
fn finds_gogs_save_folders_in_the_prefix() {
    let prefix = TestDir::new("cloud-gog");
    let user = prefix.join("drive_c/users/steamuser");
    fs::create_dir_all(user.join("Documents/my game")).unwrap();
    let install = Path::new("/games/g");
    let config = |storage: serde_json::Value| {
        json!({ "content": { "Windows": { "cloudStorage": storage } } }).to_string()
    };
    let folders = |config: &str| save_folders(config, "42", &prefix, install);

    let named = config(json!({ "enabled": true, "locations": [
        { "name": "saves", "location": "<?DOCUMENTS?>\\My Game\\Saves" },
        { "name": "own", "location": "<?INSTALL?>/save" },
    ]}));
    let found = folders(&named).unwrap();
    assert_eq!(found[0].name, "saves");
    // Windows doesn't mind the case.
    assert_eq!(found[0].path, user.join("Documents/my game/Saves"));
    assert_eq!(found[1].path, install.join("save"));

    let unnamed = config(json!({ "enabled": true, "locations": [] }));
    assert_eq!(
        folders(&unnamed).unwrap()[0].path,
        user.join("AppData/Local/GOG.com/Galaxy/Applications/42/Storage/Shared/Files")
    );
    let off = config(json!({ "enabled": false, "locations": [] }));
    assert_eq!(folders(&off), Ok(Vec::new()));

    for location in [
        "<?DOCUMENTS?>",
        "<?DOCUMENTS?>/../..",
        "<?SOMETHING?>/x",
        "C:/Games/x",
        "<?INSTALL?>/%USER%/x",
    ] {
        let odd = config(json!({ "enabled": true, "locations": [
            { "name": "x", "location": location } ]}));
        assert!(folders(&odd).is_err(), "{location}");
    }
}

#[test]
fn reads_the_client_id_from_the_info_file() {
    assert_eq!(client_id(r#"{"clientId":"5012"}"#).as_deref(), Some("5012"));
    assert_eq!(client_id(r#"{"clientId":"../x"}"#), None);
    assert_eq!(client_id(r#"{"gameId":"1"}"#), None);
}

#[test]
fn a_transfer_that_failed_halfway_is_no_sync() {
    let done = "[Core] INFO: Successfully completed savegame download.\n";
    assert_eq!(epic_transferred(done), Ok(()));
    let holes = format!("[Core] ERROR: Download failed, status code: 500\n{done}");
    assert_eq!(
        epic_transferred(&holes),
        Err("Download failed, status code: 500".to_string())
    );
    let few = format!(
        "[Core] WARNING: Expected 3 chunks, but only found 2! Save may be incomplete.\n{done}"
    );
    assert!(epic_transferred(&few).is_err());
    assert!(epic_transferred("[cli] INFO: Uploading local savegame...\n").is_err());
}

#[test]
fn never_syncs_more_than_a_games_folder() {
    let prefix = TestDir::new("cloud-wide");
    let user = prefix.join("drive_c/users/steamuser");
    fs::create_dir_all(user.join("Documents/Game")).unwrap();
    let install = prefix.join("Games/Quail");
    fs::create_dir_all(install.join("saves")).unwrap();
    let wide = |folder: &Path| too_wide(folder, &prefix, Some(&install));
    for folder in [
        &user,
        &user.join("Documents"),
        &install,
        &prefix.join("Games"),
    ] {
        assert!(wide(folder), "{folder:?}");
    }
    assert!(!wide(&user.join("Documents/Game")));
    assert!(!wide(&install.join("saves")));
}

#[test]
fn knows_the_folder_legendary_worked_out() {
    let json = r#"{"Quail":{"save_path":"/p/x"},"Other":{"save_path":null}}"#;
    assert_eq!(epic_save_folder(json, "Quail"), Some("/p/x".into()));
    assert_eq!(epic_save_folder(json, "Other"), None);
}
