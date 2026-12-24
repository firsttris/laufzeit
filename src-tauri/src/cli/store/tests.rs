use super::*;
use crate::commands::runners::natural_cmp;
use crate::models::RunnerKind;
use clap::Parser;
use std::cmp::Ordering;
use std::path::PathBuf;

fn runner(name: &str, kind: RunnerKind) -> Runner {
    Runner {
        id: name.to_string(),
        name: name.to_string(),
        path: PathBuf::from(format!("/runners/{name}")),
        kind,
        family: crate::commands::runners::family_of(name),
        latest: false,
    }
}

#[test]
fn runner_names_compare_their_numbers_as_numbers() {
    assert_eq!(
        natural_cmp("GE-Proton10-4", "GE-Proton9-27"),
        Ordering::Greater
    );
    assert_eq!(
        natural_cmp("GE-Proton10-30", "GE-Proton10-4"),
        Ordering::Greater
    );
    assert_eq!(natural_cmp("wine-9.0", "wine-9.0"), Ordering::Equal);
    assert_eq!(natural_cmp("proton-08", "Proton-8"), Ordering::Equal);
    assert_eq!(natural_cmp("GE-Proton10", "GE-Proton10-1"), Ordering::Less);
}

#[test]
fn store_games_get_the_newest_proton() {
    let runners = [
        runner("GE-Proton9-27", RunnerKind::Proton),
        runner("wine-11.0", RunnerKind::Wine),
        runner("GE-Proton10-4", RunnerKind::Proton),
    ];
    assert_eq!(default_runner(&runners).unwrap().id, "GE-Proton10-4");
    let only_wine = [
        runner("wine-10.0", RunnerKind::Wine),
        runner("wine-11.0", RunnerKind::Wine),
    ];
    assert_eq!(default_runner(&only_wine).unwrap().id, "wine-11.0");
    assert!(default_runner(&[]).is_none());
}

#[test]
fn a_runner_given_by_name_is_kept_and_the_default_follows() {
    let runners = [
        runner("GE-Proton9-27", RunnerKind::Proton),
        runner("GE-Proton10-4", RunnerKind::Proton),
    ];
    let pick = |wanted: Option<&str>| runner_or_default(&runners, wanted.map(str::to_string));
    let newest = ("GE-Proton10-4".to_string(), RunnerChoice::Latest);
    assert_eq!(pick(None).unwrap(), newest);
    assert_eq!(pick(Some(LATEST)).unwrap(), newest);
    assert_eq!(
        pick(Some("GE-Proton9-27")).unwrap(),
        ("GE-Proton9-27".to_string(), RunnerChoice::Fixed)
    );
    assert!(pick(Some("GE-Proton8-1")).is_err());
}

fn entry(key: &str, name: &str, source: &str, game_id: Option<&str>) -> LibraryEntry {
    LibraryEntry {
        key: key.to_string(),
        name: name.to_string(),
        source: source.to_string(),
        installed: game_id.is_some(),
        game_id: game_id.map(str::to_string),
        categories: Vec::new(),
        favorite: false,
        hidden: false,
        playtime_secs: 0,
        last_played: None,
        tested: None,
        compatibility: None,
    }
}

#[test]
fn only_store_games_are_found_for_installing() {
    let entries = [
        entry(
            "3f1c2a52-0000-4000-8000-000000000000",
            "Doom",
            "local",
            Some("3f1c2a52-0000-4000-8000-000000000000"),
        ),
        entry("gog:1", "Doom II", "gog", None),
    ];
    // "doom" would match both; only the store's one counts here.
    assert_eq!(find_store_game(&entries, "doom").unwrap().key, "gog:1");
    assert!(find_store_game(&entries, "3f1c2a52").is_err());
    assert_eq!(split_key("gog:1"), Some((StoreKind::Gog, "1".to_string())));
    assert_eq!(split_key("nope"), None);
}

#[test]
fn no_store_command_holds_the_config_lock_from_the_start() {
    use clap::Parser;
    let parse = |line: &str| match super::super::Cli::try_parse_from(line.split(' '))
        .unwrap()
        .command
    {
        super::super::Command::Store(command) => command,
        other => panic!("not a store command: {other:?}"),
    };
    assert!(!changes_config(&parse("laufzeit store uninstall doom")));
    assert!(!changes_config(&parse(
        "laufzeit store install doom --runner GE-Proton10-4"
    )));
    assert!(!changes_config(&parse("laufzeit store connect epic abc")));
    assert!(!changes_config(&parse("laufzeit store sync gog")));
    assert!(!changes_config(&parse("laufzeit store list")));
}

#[test]
fn progress_shows_every_percent_in_a_terminal_and_every_ten_otherwise() {
    assert_eq!(
        progress_line("Doom", None, 0.0, false).as_deref(),
        Some("Doom: 0 %\n")
    );
    assert_eq!(progress_line("Doom", Some(0), 9.9, false), None);
    assert_eq!(
        progress_line("Doom", Some(0), 10.2, false).as_deref(),
        Some("Doom: 10 %\n")
    );
    assert_eq!(progress_line("Doom", Some(42), 42.7, true), None);
    assert_eq!(
        progress_line("Doom", Some(42), 43.0, true).as_deref(),
        Some("\rDoom: 43 %   ")
    );
    assert_eq!(
        progress_line("Doom", None, 0.0, true).as_deref(),
        Some("\rDoom: 0 %   ")
    );
}

#[test]
fn the_command_proposed_for_missing_files_runs_as_it_is() {
    let id = uuid::Uuid::new_v4();
    let message = files_missing("/games/Jotun", id);
    let command = message.split('`').nth(1).unwrap();
    let cli = crate::cli::Cli::try_parse_from(command.split(' ')).unwrap();
    assert!(matches!(
        cli.command,
        crate::cli::Command::Game(crate::cli::GameCommand::Remove { game, keep_files: true })
            if game == id.to_string()
    ));
}
