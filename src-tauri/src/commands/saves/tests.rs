use super::archive::{save_folders, target_of};
use super::*;
use crate::test_util::TestDir;

const ID: &str = "6f2c1a3e-0000-4000-8000-000000000001";

fn game(id: &str, name: &str, prefix: &Path) -> Game {
    serde_json::from_value(serde_json::json!({
        "id": id, "name": name, "exe_path": "/g/game.exe", "prefix_path": prefix, "runner_id": "r",
    }))
    .unwrap()
}

fn config(games: Vec<Game>) -> AppConfig {
    let mut config: AppConfig = serde_json::from_value(serde_json::json!({
        "runners_dir": "/r", "prefixes": [], "games": [],
    }))
    .unwrap();
    config.games = games;
    config
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn names(prefix: &Path) -> Vec<String> {
    save_files(prefix)
        .iter()
        .map(|file| file.name.display().to_string())
        .collect()
}

#[test]
fn finds_saves_but_no_caches_links_or_windows_files() {
    let prefix = TestDir::new("saves-find");
    let user = prefix.join("drive_c/users/steamuser");
    write(&user.join("Documents/My Games/Quake/save.sav"), "1");
    write(&user.join("AppData/Local/Hades/Saved/a.sav"), "1");
    write(&user.join("AppData/Local/Temp/junk"), "1");
    write(&user.join("AppData/Roaming/Microsoft/x"), "1");
    write(&user.join("AppData/Local/Game/GPUCache/data"), "1");
    write(&user.join("Documents/desktop.ini"), "1");
    write(&user.join("Pictures/p.png"), "1");
    write(&prefix.join("drive_c/users/Public/Documents/s.sav"), "1");
    // As Wine links it to the user's own folder.
    let mine = TestDir::new("saves-mine");
    write(&mine.join("letter.txt"), "1");
    std::os::unix::fs::symlink(&*mine, user.join("Saved Games")).unwrap();
    std::os::unix::fs::symlink("Documents", user.join("My Documents")).unwrap();

    assert_eq!(
        names(&prefix),
        [
            "public/Documents/s.sav",
            "user/AppData/Local/Hades/Saved/a.sav",
            "user/Documents/My Games/Quake/save.sav",
        ]
    );
}

#[test]
fn a_restore_brings_back_exactly_what_was_and_can_be_undone() {
    let (prefix, dir) = (TestDir::new("saves-prefix"), TestDir::new("saves-dir"));
    let docs = prefix.join("drive_c/users/steamuser/Documents");
    let game = game(ID, "Quake", &prefix);
    write(&docs.join("Quake/1.sav"), "old");
    let backup = back_up(&game, &save_files(&prefix), &dir, false).unwrap();
    assert_eq!((backup.files, backup.before_restore), (1, false));

    write(&docs.join("Quake/1.sav"), "new");
    write(&docs.join("Quake/2.sav"), "later");
    let current = save_files(&prefix);
    let undo = back_up(&game, &current, &dir, true).unwrap();
    assert!(undo.before_restore);
    assert_eq!(put_back(Path::new(&backup.path), &prefix, &current), Ok(1));
    assert_eq!(read(&docs.join("Quake/1.sav")), "old");
    assert!(!docs.join("Quake/2.sav").exists());

    put_back(Path::new(&undo.path), &prefix, &save_files(&prefix)).unwrap();
    assert_eq!(read(&docs.join("Quake/1.sav")), "new");
    assert_eq!(read(&docs.join("Quake/2.sav")), "later");
    // Nothing of the restore stays behind.
    let users: Vec<_> = fs::read_dir(prefix.join("drive_c/users"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(users, ["steamuser"]);
}

#[test]
fn saves_move_to_a_prefix_with_another_user() {
    let (from, to) = (TestDir::new("saves-from"), TestDir::new("saves-to"));
    let dir = TestDir::new("saves-dir2");
    write(&from.join("drive_c/users/deck/Saved Games/a.sav"), "a");
    fs::create_dir_all(to.join("drive_c/users/steamuser")).unwrap();
    let backup = back_up(&game(ID, "Quake", &from), &save_files(&from), &dir, false).unwrap();
    put_back(Path::new(&backup.path), &to, &[]).unwrap();
    assert_eq!(
        read(&to.join("drive_c/users/steamuser/Saved Games/a.sav")),
        "a"
    );
}

#[test]
fn a_failed_restore_leaves_the_saves_as_they_were() {
    let (prefix, dir) = (TestDir::new("saves-fail"), TestDir::new("saves-dir3"));
    let docs = prefix.join("drive_c/users/steamuser/Documents");
    let game = game(ID, "Quake", &prefix);
    write(&docs.join("a/1.sav"), "old");
    write(&docs.join("b/2.sav"), "old");
    let backup = back_up(&game, &save_files(&prefix), &dir, false).unwrap();
    fs::remove_dir_all(docs.join("b")).unwrap();
    write(&docs.join("a/1.sav"), "new");
    let current = save_files(&prefix);
    // Not a save (a link), and in the way of the folder `b`.
    std::os::unix::fs::symlink("/nowhere", docs.join("b")).unwrap();
    // A linked folder is left alone, the rest still restored.
    assert_eq!(put_back(Path::new(&backup.path), &prefix, &current), Ok(1));
    assert_eq!(read(&docs.join("a/1.sav")), "old");

    // A socket is no save either, and no folder can be made in its place.
    write(&docs.join("a/1.sav"), "newer");
    fs::remove_file(docs.join("b")).unwrap();
    let _socket = std::os::unix::net::UnixListener::bind(docs.join("b")).unwrap();
    assert!(put_back(Path::new(&backup.path), &prefix, &save_files(&prefix)).is_err());
    assert_eq!(read(&docs.join("a/1.sav")), "newer");
}

#[test]
fn an_archive_only_writes_into_the_save_folders() {
    let folders = save_folders(Path::new("/p"));
    let target = |name: &str| target_of(&folders, Path::new(name));
    assert_eq!(
        target("user/Documents/a/b.sav"),
        Some("/p/drive_c/users/steamuser/Documents/a/b.sav".into())
    );
    assert_eq!(target("user/Documents/../../x"), None);
    assert_eq!(target("user/Desktop/x"), None);
    assert_eq!(target("/etc/passwd"), None);
    assert_eq!(target("user/Documents"), None);
}

#[test]
fn finds_the_backups_of_a_game_that_was_added_again() {
    let saves = TestDir::new("saves-list");
    let prefix = TestDir::new("saves-list-prefix");
    write(&prefix.join("drive_c/users/steamuser/Documents/a.sav"), "a");
    let files = save_files(&prefix);
    let other_id = "6f2c1a3e-0000-4000-8000-000000000002";
    let gone_id = "6f2c1a3e-0000-4000-8000-000000000003";
    let (quake, other) = (game(ID, "Quake", &prefix), game(other_id, "quake", &prefix));
    for id in [ID, other_id, gone_id] {
        back_up(&quake, &files, &saves.join(id), false).unwrap();
    }
    write(&saves.join(ID).join("broken.tar.gz"), "no archive");
    // The one of a game still in the library is that game's.
    let config = config(vec![quake.clone(), other]);
    let found = backups_of(&saves, &config, &quake);
    assert_eq!(found.len(), 2);
    assert!(!found.iter().any(|backup| backup.path.contains(other_id)));
}

#[test]
fn only_a_few_backups_from_before_restores_are_kept() {
    let (prefix, dir) = (TestDir::new("saves-prune"), TestDir::new("saves-dir4"));
    write(&prefix.join("drive_c/users/steamuser/Documents/a.sav"), "a");
    let game = game(ID, "Quake", &prefix);
    let files = save_files(&prefix);
    for before_restore in [true, true, true, true, true, false] {
        back_up(&game, &files, &dir, before_restore).unwrap();
    }
    prune_before_restore(&dir);
    let left: Vec<bool> = archives(&dir)
        .iter()
        .map(|path| describe(path).unwrap().before_restore)
        .collect();
    assert_eq!(left.len(), KEEP_BEFORE_RESTORE + 1);
    assert_eq!(left.iter().filter(|before| !**before).count(), 1);
}

#[test]
fn saves_outside_the_profile_are_copied_before_a_change() {
    let (prefix, dir) = (TestDir::new("saves-out"), TestDir::new("saves-dir-out"));
    let game = game(ID, "Quake", &prefix);
    let inside = prefix.join("drive_c/users/steamuser/Documents/Quake");
    write(&inside.join("1.sav"), "in");
    let own = prefix.join("drive_c/Quake/save");
    write(&own.join("slot/1.sav"), "one");

    back_up_folder(&dir, &game, &inside).unwrap();
    assert_eq!(archives(&dir).len(), 1);
    assert!(!dir.join("replaced").exists());

    back_up_folder(&dir, &game, &own).unwrap();
    assert_eq!(read(&dir.join("replaced/save/slot/1.sav")), "one");
    // The copy before doesn't mix with the new one.
    fs::remove_file(own.join("slot/1.sav")).unwrap();
    write(&own.join("2.sav"), "two");
    back_up_folder(&dir, &game, &own).unwrap();
    assert!(!dir.join("replaced/save/slot").exists());
    assert_eq!(read(&dir.join("replaced/save/2.sav")), "two");
}

#[test]
fn finds_the_saves_of_a_prefix_from_elsewhere_after_its_first_launch() {
    let prefix = TestDir::new("saves-imported");
    let save = prefix.join("drive_c/users/deck/Documents/Quake/1.sav");
    write(&save, "progress");
    assert_eq!(names(&prefix), ["user/Documents/Quake/1.sav"]);
    // Each launch with a Wine runner does this. Wine goes on with `deck`.
    crate::commands::games::steer_profile_to_steamuser(&prefix).unwrap();
    assert_eq!(names(&prefix), ["user/Documents/Quake/1.sav"]);
}

#[test]
fn folders_of_the_same_name_are_each_copied_before_a_change() {
    let (prefix, dir) = (TestDir::new("saves-two"), TestDir::new("saves-dir-two"));
    let game = game(ID, "Quake", &prefix);
    // A GOG game may have several folders of saves.
    let folders = ["profiles", "campaign"].map(|name| prefix.join("Quake").join(name).join("save"));
    for folder in &folders {
        write(&folder.join("1.sav"), &folder.display().to_string());
        back_up_folder(&dir, &game, folder).unwrap();
    }
    let copies: Vec<String> = files_below(&dir).iter().map(|path| read(path)).collect();
    for folder in &folders {
        assert!(
            copies.contains(&folder.display().to_string()),
            "no copy of {}",
            folder.display()
        );
    }
}

#[test]
fn a_new_prefix_keeps_its_documents_to_itself() {
    let mine = TestDir::new("my-documents");
    let prefix = TestDir::new("documents-prefix");
    let user = prefix.join("drive_c/users/steamuser");
    fs::create_dir_all(user.join("AppData")).unwrap();
    std::os::unix::fs::symlink(&*mine, user.join("Documents")).unwrap();
    assert_eq!(linked_documents(&prefix), fs::canonicalize(&*mine).ok());
    unlink_documents(&prefix).unwrap();
    assert!(user.join("Documents").is_dir() && !user.join("Documents").is_symlink());
    assert_eq!(linked_documents(&prefix), None);
    assert!(mine.is_dir());

    // One within the prefix, as Wine makes `My Documents`, is no problem.
    std::os::unix::fs::symlink("Documents", user.join("My Documents")).unwrap();
    assert_eq!(linked_documents(&prefix), None);
}
