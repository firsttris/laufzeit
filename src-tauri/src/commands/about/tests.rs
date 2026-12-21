use super::*;

#[test]
fn links_the_release_of_a_version() {
    assert_eq!(
        release_url("0.1.4"),
        "https://github.com/firsttris/laufzeit/releases/tag/v0.1.4"
    );
}

#[test]
fn only_versions_go_into_the_release_url() {
    assert!(is_version("0.3.0"));
    assert!(is_version("1.0.0-beta.1"));
    assert!(!is_version(""));
    assert!(!is_version("v0.3.0"));
    assert!(!is_version("0.3.0/../../evil"));
    assert!(!is_version("0.3.0?x=1"));
}
