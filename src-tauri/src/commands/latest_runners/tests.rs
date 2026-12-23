use super::*;
use std::path::PathBuf;

use RunnerChoice::{Fixed, Latest, Unknown};

fn game(id: u128, prefix: &str, runner: &str, choice: RunnerChoice) -> Game {
    let mut game: Game = serde_json::from_value(serde_json::json!({
        "id": Uuid::from_u128(id),
        "name": format!("Game {id}"),
        "exe_path": "/game.exe",
        "prefix_path": prefix,
        "runner_id": runner,
    }))
    .unwrap();
    game.runner_choice = choice;
    game
}

fn runners(names: &[&str]) -> Vec<Runner> {
    names
        .iter()
        .map(|name| Runner {
            id: name.to_string(),
            name: name.to_string(),
            path: PathBuf::from(name),
            kind: if name.starts_with("wine") {
                RunnerKind::Wine
            } else {
                RunnerKind::Proton
            },
            family: family_of(name),
            latest: false,
        })
        .collect()
}

/// The games' runners after they followed.
fn followed(mut games: Vec<Game>, installed: &[&str], running: &[u128]) -> Vec<String> {
    let moves = moves(&games, &runners(installed), |id| {
        running.contains(&id.as_u128())
    });
    apply(&mut games, &moves);
    games.into_iter().map(|game| game.runner_id).collect()
}

const INSTALLED: &[&str] = &["GE-Proton9-27", "GE-Proton10-4", "proton-cachyos-10.0-1"];

#[test]
fn only_games_set_to_the_newest_move_and_stay_with_their_kind() {
    let games = vec![
        game(1, "/a", "GE-Proton9-27", Latest),
        game(2, "/b", "GE-Proton9-27", Fixed),
        game(3, "/c", "GE-Proton9-27", Unknown),
        game(4, "/d", "proton-cachyos-9.0-7", Latest),
    ];
    assert_eq!(
        followed(games, INSTALLED, &[]),
        [
            "GE-Proton10-4",
            "GE-Proton9-27",
            "GE-Proton9-27",
            "proton-cachyos-10.0-1"
        ]
    );
}

#[test]
fn the_games_of_a_prefix_move_together() {
    let games = vec![
        game(1, "/shared", "GE-Proton9-27", Latest),
        game(2, "/shared", "GE-Proton9-27", Unknown),
    ];
    assert_eq!(
        followed(games, INSTALLED, &[]),
        ["GE-Proton10-4", "GE-Proton10-4"]
    );
}

#[test]
fn a_game_with_its_own_runner_keeps_its_prefix_as_it_is() {
    let games = vec![
        game(1, "/shared", "GE-Proton9-27", Latest),
        game(2, "/shared", "GE-Proton9-27", Fixed),
    ];
    assert_eq!(
        followed(games, INSTALLED, &[]),
        ["GE-Proton9-27", "GE-Proton9-27"]
    );
}

#[test]
fn a_running_game_keeps_its_prefix_as_it_is() {
    let games = vec![
        game(1, "/shared", "GE-Proton9-27", Latest),
        game(2, "/shared", "GE-Proton9-27", Latest),
        game(3, "/other", "GE-Proton9-27", Latest),
    ];
    assert_eq!(
        followed(games, INSTALLED, &[2]),
        ["GE-Proton9-27", "GE-Proton9-27", "GE-Proton10-4"]
    );
}

#[test]
fn without_a_runner_of_its_kind_a_game_keeps_the_one_it_names() {
    let games = vec![game(1, "/a", "GE-Proton9-27", Latest)];
    assert_eq!(followed(games, &["wine-11.0"], &[]), ["GE-Proton9-27"]);
}

#[test]
fn a_deleted_newest_runner_gives_way_to_the_newest_left() {
    let games = vec![game(1, "/a", "GE-Proton11-1", Latest)];
    assert_eq!(followed(games, INSTALLED, &[]), ["GE-Proton10-4"]);
}

#[test]
fn all_proton_games_without_a_choice_are_set_to_the_newest() {
    let mut games = vec![
        game(1, "/a", "GE-Proton9-27", Unknown),
        game(2, "/b", "GE-Proton9-27", Fixed),
        game(3, "/c", "wine-11.0", Unknown),
        game(4, "/shared", "GE-Proton9-27", Unknown),
        game(5, "/shared", "GE-Proton9-27", Fixed),
        game(6, "/d", "GE-Proton10-4", Latest),
    ];
    let installed = runners(&["GE-Proton9-27", "GE-Proton10-4", "wine-11.0"]);
    assert_eq!(set_to_latest(&mut games, &installed, &[]), 1);
    let choices: Vec<_> = games.iter().map(|game| game.runner_choice).collect();
    assert_eq!(choices, [Latest, Fixed, Unknown, Unknown, Fixed, Latest]);
    assert_eq!(set_to_latest(&mut games, &installed, &[]), 0);
}

#[test]
fn games_on_a_kept_runner_stay_on_it_from_now_on() {
    let mut games = vec![
        game(1, "/a", "GE-Proton9-27", Unknown),
        game(2, "/b", "GE-Proton10-4", Unknown),
        game(3, "/c", "GE-Proton9-27", Latest),
    ];
    let keep = ["GE-Proton9-27".to_string()];
    assert_eq!(set_to_latest(&mut games, &runners(INSTALLED), &keep), 1);
    let choices: Vec<_> = games.iter().map(|game| game.runner_choice).collect();
    assert_eq!(choices, [Fixed, Latest, Latest]);
}
