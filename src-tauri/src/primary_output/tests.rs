use super::*;

const DP1: RROutput = 1;
const DP2: RROutput = 2;
const HDMI: RROutput = 3;

#[test]
fn one_game_switches_and_switches_back() {
    let mut switched = None;
    assert_eq!(begin(&mut switched, DP1, DP2), (true, Some(DP2)));
    assert_eq!(end(&mut switched, DP2), Some(DP1));
    assert_eq!(switched, None);
}

#[test]
fn nothing_happens_on_the_primary_already() {
    let mut switched = None;
    assert_eq!(begin(&mut switched, DP1, DP1), (false, None));
    assert_eq!(switched, None);
}

// Two games on different monitors, the first one exiting first: the
// original primary comes back once both have exited.
#[test]
fn overlapping_games_restore_the_original_primary() {
    let mut switched = None;
    assert_eq!(begin(&mut switched, DP1, DP2), (true, Some(DP2)));
    assert_eq!(begin(&mut switched, DP2, DP1), (true, Some(DP1)));
    assert_eq!(end(&mut switched, DP1), None);
    // DP1 is the original, so nothing to switch back.
    assert_eq!(end(&mut switched, DP1), None);
    assert_eq!(switched, None);

    assert_eq!(begin(&mut switched, DP1, DP2), (true, Some(DP2)));
    assert_eq!(begin(&mut switched, DP2, HDMI), (true, Some(HDMI)));
    assert_eq!(end(&mut switched, HDMI), None);
    assert_eq!(end(&mut switched, HDMI), Some(DP1));
}

// A second game on the monitor the first one already made the primary
// still counts, so the first one exiting doesn't switch back under it.
#[test]
fn a_game_on_the_switched_monitor_keeps_it() {
    let mut switched = None;
    assert_eq!(begin(&mut switched, DP1, DP2), (true, Some(DP2)));
    assert_eq!(begin(&mut switched, DP2, DP2), (true, None));
    assert_eq!(end(&mut switched, DP2), None);
    assert_eq!(end(&mut switched, DP2), Some(DP1));
}

#[test]
fn a_primary_picked_meanwhile_stays() {
    let mut switched = None;
    begin(&mut switched, DP1, DP2);
    assert_eq!(end(&mut switched, HDMI), None);

    // Picked between two launches: it's what the last exit goes back to.
    begin(&mut switched, DP1, DP2);
    assert_eq!(begin(&mut switched, HDMI, DP1), (true, Some(DP1)));
    end(&mut switched, DP1);
    assert_eq!(end(&mut switched, DP1), Some(HDMI));
}

#[test]
fn the_kwin_script_names_its_monitors_as_json() {
    let script = kwin::script(&["DP-2".into(), "Odyssey \"G7\"".into()]);
    assert!(script.contains(r#"const targets = ["DP-2","Odyssey \"G7\""];"#));
    assert!(script.contains("workspace.windowAdded.connect"));
}

/// A stand-in for KWin's scripting on a private session bus.
mod fake_kwin {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    pub struct State {
        /// Whether loadScript refuses, as KWin does for a broken script.
        pub refuse: bool,
        /// Whether Laufzeit's script is loaded.
        pub loaded: bool,
        /// How often KWin was asked to read its configuration again.
        pub reconfigured: usize,
        next_id: i32,
    }

    struct Scripting(Arc<Mutex<State>>);

    #[zbus::interface(name = "org.kde.kwin.Scripting")]
    impl Scripting {
        #[zbus(name = "loadScript")]
        fn load_script(&self, _path: String, _plugin: String) -> i32 {
            let mut state = self.0.lock().unwrap();
            if state.refuse || state.loaded {
                return -1;
            }
            state.loaded = true;
            state.next_id += 1;
            state.next_id % 8
        }

        #[zbus(name = "unloadScript")]
        fn unload_script(&self, _plugin: String) -> bool {
            std::mem::replace(&mut self.0.lock().unwrap().loaded, false)
        }
    }

    struct Kwin(Arc<Mutex<State>>);

    #[zbus::interface(name = "org.kde.KWin")]
    impl Kwin {
        #[zbus(name = "reconfigure")]
        fn reconfigure(&self) {
            self.0.lock().unwrap().reconfigured += 1;
        }
    }

    struct Script;

    #[zbus::interface(name = "org.kde.kwin.Script")]
    impl Script {
        #[zbus(name = "run")]
        fn run(&self) {}
    }

    pub struct Bus {
        daemon: Child,
        _kwin: zbus::Connection,
        pub state: Arc<Mutex<State>>,
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
        }
    }

    /// Starts a session bus with the fake KWin on it, and points
    /// `DBUS_SESSION_BUS_ADDRESS` at it.
    pub fn start() -> (std::sync::MutexGuard<'static, ()>, Bus) {
        // One bus at a time: the address is process-wide, as is the count
        // of running games.
        static ONE: Mutex<()> = Mutex::new(());
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", address.trim());
        let state = Arc::new(Mutex::new(State::default()));
        let mut builder = zbus::connection::Builder::address(address.trim())
            .name("org.kde.KWin")
            .serve_at("/Scripting", Scripting(state.clone()))
            .serve_at("/KWin", Kwin(state.clone()));
        for id in 0..8 {
            builder = builder.serve_at(format!("/Scripting/Script{id}"), Script);
        }
        let kwin = zbus::block_on(builder.build()).unwrap();
        (
            one,
            Bus {
                daemon,
                _kwin: kwin,
                state,
            },
        )
    }
}

// A launch KWin refused in between mustn't make the first game's exit
// unload the script a later game still runs with.
#[test]
fn a_refused_kwin_script_keeps_the_count_of_running_games() {
    let (_one, bus) = fake_kwin::start();
    let dir = std::env::temp_dir().join(format!("laufzeit-kwin-refused-{}", std::process::id()));
    let targets = ["DP-2".to_string()];

    let first = kwin::move_game_windows(&dir, &targets, None).expect("first launch");
    bus.state.lock().unwrap().refuse = true;
    assert!(kwin::move_game_windows(&dir, &targets, None).is_none());
    bus.state.lock().unwrap().refuse = false;
    let third = kwin::move_game_windows(&dir, &targets, None).expect("third launch");

    drop(first);
    assert!(
        bus.state.lock().unwrap().loaded,
        "the script was unloaded while the third game still runs"
    );
    drop(third);
    assert!(!bus.state.lock().unwrap().loaded);
    let _ = std::fs::remove_dir_all(dir);
}

// A Laufzeit starting next to one that runs a game (a Steam shortcut's
// `--run` is a process of its own) mustn't take the running game's script
// away as a crashed one's leftover.
#[test]
fn a_starting_laufzeit_keeps_the_kwin_script_of_a_running_one() {
    let (_one, bus) = fake_kwin::start();
    let dir = std::env::temp_dir().join(format!("laufzeit-kwin-leftover-{}", std::process::id()));

    let game = kwin::move_game_windows(&dir, &["DP-2".to_string()], None).expect("launch");
    // What another Laufzeit process does at its start.
    kwin::unload_leftover(None);
    assert!(
        bus.state.lock().unwrap().loaded,
        "the running game's script was unloaded as a leftover"
    );
    drop(game);
    assert!(!bus.state.lock().unwrap().loaded);

    // A crashed one's leftover still goes.
    bus.state.lock().unwrap().loaded = true;
    kwin::unload_leftover(None);
    assert!(!bus.state.lock().unwrap().loaded);
    let _ = std::fs::remove_dir_all(dir);
}

/// A `kwinrulesrc` with two rules of the user's, as System Settings writes it.
const USER_RULES: &str = "[$Version]\nupdate_info=kwinrules.upd:replace-placement-string-to-enum\n\n[1b4c]\nDescription=Firefox on desktop 2\nwmclass=firefox\nwmclassmatch=1\n\n[General]\ncount=2\nrules=1b4c,9e0f\n\n[9e0f]\nDescription=Steam small\nwmclass=steam\nwmclassmatch=1\n";

fn rule_group(text: &str) -> Vec<&str> {
    text.split("[laufzeit-launch-monitor]\n")
        .nth(1)
        .expect("the rule's group")
        .split("\n\n")
        .next()
        .unwrap()
        .lines()
        .collect()
}

#[test]
fn the_window_rule_comes_first_and_leaves_the_users_rules_alone() {
    let text = kwin::with_rule(USER_RULES, 1);
    assert!(text.contains("\n[General]\ncount=3\nrules=laufzeit-launch-monitor,1b4c,9e0f\n"));
    for kept in [
        "[$Version]\nupdate_info=kwinrules.upd:replace-placement-string-to-enum\n",
        "[1b4c]\nDescription=Firefox on desktop 2\nwmclass=firefox\nwmclassmatch=1\n",
        "[9e0f]\nDescription=Steam small\nwmclass=steam\nwmclassmatch=1\n",
    ] {
        assert!(text.contains(kept), "lost {kept:?} in\n{text}");
    }
    let rule = rule_group(&text);
    for line in [
        "screen=1",
        "screenrule=2",
        "wmclasscomplete=true",
        "wmclassmatch=3",
    ] {
        assert!(rule.contains(&line), "{line} missing in {rule:?}");
    }
    // KConfig reads a backslash as an escape.
    assert!(!text.contains('\\'));
}

#[test]
fn a_later_launch_replaces_the_rule_and_its_removal_restores_the_file() {
    let first = kwin::with_rule(USER_RULES, 0);
    let second = kwin::with_rule(&first, 2);
    assert_eq!(second.matches("[laufzeit-launch-monitor]").count(), 1);
    assert_eq!(second.matches("laufzeit-launch-monitor").count(), 2);
    assert!(rule_group(&second).contains(&"screen=2"));

    let restored = kwin::without_rule(&second).expect("the rule was there");
    assert_eq!(restored, USER_RULES);
    assert_eq!(kwin::without_rule(USER_RULES), None);
}

#[test]
fn without_a_rules_file_the_rule_is_the_only_one() {
    let text = kwin::with_rule("", 0);
    assert!(
        text.starts_with("[General]\nrules=laufzeit-launch-monitor\n\n[laufzeit-launch-monitor]\n")
    );
    assert_eq!(
        kwin::without_rule(&text).as_deref(),
        Some("[General]\nrules=\n")
    );
}

/// The window classes the rule's pattern is matched against, as KWin builds
/// them with `wmclasscomplete`: "<name> <class>".
#[test]
fn the_rule_matches_the_windows_the_script_moves() {
    let text = kwin::with_rule("", 0);
    let pattern = rule_group(&text)
        .iter()
        .find_map(|line| line.strip_prefix("wmclass="))
        .unwrap()
        .to_string();
    let pattern = regex::Regex::new(&pattern).unwrap();
    for game in [
        "game.exe game.exe",
        "Game.EXE Game.EXE",
        "steam_app_1091500 steam_app_1091500",
        "explorer.exe wine",
    ] {
        assert!(pattern.is_match(game), "{game}");
    }
    for other in [
        "firefox firefox",
        "steam steam",
        "exe-viewer exe",
        "laufzeit laufzeit",
    ] {
        assert!(!pattern.is_match(other), "{other}");
    }
}

#[test]
fn the_rule_counts_monitors_in_plasmas_order() {
    // Shortened from `kscreen-doctor -j`: DP-2 is Plasma's primary.
    let json = r#"{"outputs": [
        {"name": "DP-1", "enabled": true, "priority": 2},
        {"name": "HDMI-A-1", "enabled": false, "priority": 0},
        {"name": "DP-2", "enabled": true, "priority": 1},
        {"name": "DP-3", "enabled": true, "priority": 3}
    ]}"#;
    let index = |target: &str| kwin::screen_index(json, &[target.to_string()]);
    assert_eq!(index("DP-2"), Some(0));
    assert_eq!(index("DP-1"), Some(1));
    assert_eq!(index("DP-3"), Some(2));
    assert_eq!(index("HDMI-A-1"), None);
    // GDK's model name matches no output; KWin's connector name comes first.
    assert_eq!(
        kwin::screen_index(json, &["Odyssey G7".into(), "DP-3".into()]),
        Some(2)
    );
    assert_eq!(kwin::screen_index("not json", &["DP-2".into()]), None);
}

#[test]
fn the_window_rule_lasts_while_games_run() {
    let (_one, bus) = fake_kwin::start();
    let dir = std::env::temp_dir().join(format!("laufzeit-kwin-rule-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("kwinrulesrc");
    std::fs::write(&file, USER_RULES).unwrap();
    let rule = |screen| {
        Some(kwin::RulePlacement {
            file: file.clone(),
            screen,
        })
    };
    let targets = ["DP-2".to_string()];

    let first = kwin::move_game_windows(&dir, &targets, rule(1)).expect("first launch");
    assert!(rule_group(&std::fs::read_to_string(&file).unwrap()).contains(&"screen=1"));
    assert!(bus.state.lock().unwrap().reconfigured >= 1);
    let second = kwin::move_game_windows(&dir, &targets, rule(0)).expect("second launch");
    assert!(rule_group(&std::fs::read_to_string(&file).unwrap()).contains(&"screen=0"));

    drop(first);
    assert!(std::fs::read_to_string(&file)
        .unwrap()
        .contains("[laufzeit-launch-monitor]"));
    let before = bus.state.lock().unwrap().reconfigured;
    drop(second);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), USER_RULES);
    assert!(bus.state.lock().unwrap().reconfigured > before);

    // A refused script brings no rule either.
    bus.state.lock().unwrap().refuse = true;
    assert!(kwin::move_game_windows(&dir, &targets, rule(1)).is_none());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), USER_RULES);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_crashed_laufzeits_window_rule_goes_at_the_next_start() {
    let (_one, _bus) = fake_kwin::start();
    let dir = std::env::temp_dir().join(format!("laufzeit-kwin-rule-left-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("kwinrulesrc");
    std::fs::write(&file, kwin::with_rule(USER_RULES, 1)).unwrap();

    // A running Laufzeit's rule stays.
    let game = kwin::move_game_windows(
        &dir,
        &["DP-2".to_string()],
        Some(kwin::RulePlacement {
            file: file.clone(),
            screen: 1,
        }),
    )
    .expect("launch");
    kwin::unload_leftover(Some(&file));
    assert!(std::fs::read_to_string(&file)
        .unwrap()
        .contains("[laufzeit-launch-monitor]"));
    drop(game);

    std::fs::write(&file, kwin::with_rule(USER_RULES, 1)).unwrap();
    kwin::unload_leftover(Some(&file));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), USER_RULES);
    let _ = std::fs::remove_dir_all(dir);
}

/// A `kwinrulesrc` from before KWin 5.20 lists its rules by `count=` alone,
/// in groups `[1]`, `[2]`, …; KWin still reads it that way while `rules=` is
/// missing (`RuleBookSettings::usrRead`).
const LEGACY_USER_RULES: &str = "[1]\nDescription=Firefox on desktop 2\nwmclass=firefox\nwmclassmatch=1\n\n[2]\nDescription=Steam small\nwmclass=steam\nwmclassmatch=1\n\n[General]\ncount=2\n";

fn listed_rules(text: &str) -> Vec<String> {
    text.split("[General]\n")
        .nth(1)
        .expect("[General]")
        .lines()
        .find_map(|line| line.strip_prefix("rules="))
        .map(|ids| {
            ids.split(',')
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_legacy_rules_file_keeps_the_users_rules_with_and_after_the_window_rule() {
    let text = kwin::with_rule(LEGACY_USER_RULES, 1);
    assert_eq!(
        listed_rules(&text),
        ["laufzeit-launch-monitor", "1", "2"],
        "the user's rules are no longer listed in\n{text}"
    );
    let restored = kwin::without_rule(&text).expect("the rule was there");
    assert_eq!(
        listed_rules(&restored),
        ["1", "2"],
        "the user's rules are gone for good in\n{restored}"
    );
    assert!(restored.contains("count=2"), "{restored}");
}

#[test]
fn a_rule_that_cant_be_rewritten_for_a_later_launch_still_goes_with_the_last_game() {
    let (_one, _bus) = fake_kwin::start();
    let dir = std::env::temp_dir().join(format!("laufzeit-kwin-rule-stuck-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("kwinrulesrc");
    std::fs::write(&file, USER_RULES).unwrap();
    let rule = |screen| {
        Some(kwin::RulePlacement {
            file: file.clone(),
            screen,
        })
    };
    let targets = ["DP-2".to_string()];

    let first = kwin::move_game_windows(&dir, &targets, rule(1)).expect("first launch");
    // The next write fails: its temporary file can't be created.
    std::fs::create_dir_all(file.with_extension("laufzeit-tmp")).unwrap();
    let second = kwin::move_game_windows(&dir, &targets, rule(0)).expect("second launch");
    std::fs::remove_dir_all(file.with_extension("laufzeit-tmp")).unwrap();
    drop(first);
    drop(second);

    let text = std::fs::read_to_string(&file).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(text, USER_RULES, "the rule outlived the games");
}

#[cfg(unix)]
#[test]
fn a_symlinked_rules_file_stays_a_symlink() {
    let (_one, _bus) = fake_kwin::start();
    let dir = std::env::temp_dir().join(format!("laufzeit-kwin-rule-link-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // As dotfile managers (GNU Stow, home-manager, chezmoi's symlink mode) do.
    let target = dir.join("dotfiles-kwinrulesrc");
    std::fs::write(&target, USER_RULES).unwrap();
    let file = dir.join("kwinrulesrc");
    std::os::unix::fs::symlink(&target, &file).unwrap();

    let game = kwin::move_game_windows(
        &dir,
        &["DP-2".to_string()],
        Some(kwin::RulePlacement {
            file: file.clone(),
            screen: 1,
        }),
    )
    .expect("launch");
    let during = std::fs::read_to_string(&target).unwrap();
    drop(game);

    let still_link = std::fs::symlink_metadata(&file)
        .unwrap()
        .file_type()
        .is_symlink();
    let after = std::fs::read_to_string(&target).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(still_link, "kwinrulesrc was replaced by a regular file");
    assert!(during.contains("[laufzeit-launch-monitor]"), "{during}");
    assert_eq!(after, USER_RULES);
}
