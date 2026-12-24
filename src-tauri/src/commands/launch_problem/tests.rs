use super::*;
use crate::test_util::TestDir;

const NEEDS_MSVCP: &str = r#"0024:err:module:import_dll Library MSVCP140.dll (which is needed by L"Z:\\g\\game.exe") not found
0024:err:module:loader_init Importing dlls for L"Z:\\g\\game.exe" failed, status c0000135
"#;

#[test]
fn names_the_package_with_a_missing_library() {
    let Some(AppError::GameLibraryMissing { library, packages }) = cause_in(NEEDS_MSVCP) else {
        panic!("not found");
    };
    assert_eq!(
        (library.as_str(), packages.as_str()),
        ("MSVCP140.dll", "vcrun2022")
    );

    let packages = |library| packages_with(library);
    assert_eq!(packages("vcruntime140_1"), "vcrun2022");
    assert_eq!(packages("msvcr120"), "vcrun2013");
    assert_eq!(packages("mfc90u"), "vcrun2008");
    assert_eq!(packages("d3dx9_43"), "d3dx9");
    assert_eq!(packages("xinput1_3"), "xinput");
    assert_eq!(packages("x3daudio1_7"), "xact xact_x64");
    assert_eq!(packages("steam_api64"), "");
}

#[test]
fn a_library_no_package_has_is_the_games_own() {
    let log = NEEDS_MSVCP.replace("MSVCP140.dll", "steam_api64.dll");
    assert!(matches!(
        cause_in(&log),
        Some(AppError::GameFileMissing { library }) if library == "steam_api64.dll"
    ));
}

#[test]
fn a_library_the_program_can_do_without_is_no_cause() {
    let optional = NEEDS_MSVCP.lines().next().unwrap();
    assert!(cause_in(optional).is_none());
    assert!(cause_in("fixme: whatever\nnormal output\n").is_none());
}

#[test]
fn knows_what_wine_and_dxvk_say() {
    assert!(matches!(
        cause_in("wine: '/p/x' is not owned by you\n"),
        Some(AppError::GamePrefixNotOwned { path }) if path == "/p/x"
    ));
    assert!(matches!(
        cause_in("wine: '/p' is a 32-bit installation, it cannot support 64-bit applications.\n"),
        Some(AppError::GamePrefixNot64 { path }) if path == "/p"
    ));
    assert!(matches!(
        cause_in("err:   DxvkInstance::createInstance: Failed to create Vulkan instance\n"),
        Some(AppError::GameNeedsVulkan)
    ));
    assert!(matches!(
        cause_in("0024:err:mscoree:get_mono_path_registry Wine Mono is not installed\n"),
        Some(AppError::GameNeedsDotnet)
    ));
}

#[test]
fn only_a_failed_start_is_explained() {
    let dir = TestDir::new("launch-problem");
    let (exe, log) = (dir.join("game.exe"), dir.join("log.txt"));
    fs::write(&log, NEEDS_MSVCP).unwrap();
    let soon = Duration::from_secs(2);
    assert!(matches!(
        explain(&exe, &log, soon),
        Some(AppError::GameExeMissing { .. })
    ));
    fs::write(&exe, "").unwrap();
    assert!(matches!(
        explain(&exe, &log, soon),
        Some(AppError::GameLibraryMissing { .. })
    ));
    assert!(explain(&exe, &log, Duration::from_secs(3600)).is_none());
}

#[test]
fn someone_elses_logging_is_left_alone() {
    assert!(proton_debug_env(|name| name == "PROTON_LOG").is_empty());
    let mut env = proton_debug_env(|_| false);
    let quiet = env.clone();
    yield_to_proton_log(&mut env);
    assert_eq!(env, quiet);
    env.push(("PROTON_LOG".into(), "1".into()));
    yield_to_proton_log(&mut env);
    assert_eq!(env, [("PROTON_LOG".to_string(), "1".to_string())]);
}

#[test]
fn the_users_own_dxvk_logging_stays() {
    let mut env = proton_debug_env(|_| false);
    let own = [
        ("PROTON_LOG", "1"),
        ("DXVK_LOG_LEVEL", "debug"),
        ("DXVK_LOG_PATH", "/tmp/dxvk"),
    ]
    .map(|(name, value)| (name.to_string(), value.to_string()));
    env.extend(own.clone());
    yield_to_proton_log(&mut env);
    assert_eq!(env, own);
}

#[test]
fn a_library_another_program_did_without_isnt_named() {
    // A launcher runs without a library, then the game it starts lacks one.
    let log = format!(
        "0114:err:module:import_dll Library OpenAL32.dll (which is needed by L\"Z:\\\\g\\\\sound.dll\") not found\n{NEEDS_MSVCP}"
    );
    let Some(AppError::GameLibraryMissing { library, .. }) = cause_in(&log) else {
        panic!("not found");
    };
    assert_eq!(library, "MSVCP140.dll");
}
