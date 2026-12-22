use super::*;
use crate::test_util::TestDir;

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

#[test]
fn reads_the_mono_version_from_utf16_strings() {
    let mut module = b"\x00MZ wine-mono-9.9.9-x86.msi (ASCII, not a resource)".to_vec();
    module.extend(utf16("wine-mono-%s"));
    module.push(0);
    module.extend(utf16(
        "wine-gecko-2.47.4-x86_64.msi\0wine-mono-11.3.0-x86.msi\0mono",
    ));
    assert_eq!(mono_version_in(&module).as_deref(), Some("11.3.0"));
    assert_eq!(mono_version_in(&utf16("wine-mono-.msi")), None);
    assert_eq!(mono_version_in(b"nothing here"), None);
}

#[test]
fn layer_statuses_read_the_recorded_versions() {
    let cache = TestDir::new("layers");
    fs::create_dir_all(cache.join("dxvk")).unwrap();
    fs::write(version_file(&cache.join("dxvk")), "v2.7.1\n").unwrap();

    let picked = BTreeMap::from([("dxvk".to_string(), "v2.7.1".to_string())]);
    let statuses = layer_statuses(&cache, &picked);

    assert_eq!(statuses[0].label, "DXVK");
    assert!(statuses[0].installed);
    assert_eq!(statuses[0].version.as_deref(), Some("v2.7.1"));
    assert_eq!(statuses[1].label, "VKD3D-Proton");
    assert!(!statuses[1].installed);
    assert_eq!(statuses[1].version, None);
    assert_eq!(statuses[0].picked.as_deref(), Some("v2.7.1"));
    assert_eq!(statuses[1].picked, None);
}

#[test]
fn a_launch_fetches_a_layer_only_when_missing_or_not_the_picked_version() {
    let cache = TestDir::new("layer-pick");
    let dir = cache.join("dxvk");
    assert!(needs_install(&dir, None));
    fs::create_dir_all(&dir).unwrap();
    fs::write(version_file(&dir), "v3.2.1\n").unwrap();
    assert!(!needs_install(&dir, None));
    assert!(!needs_install(&dir, Some("v3.2.1")));
    assert!(needs_install(&dir, Some("v2.7.1")));
}

#[test]
fn only_releases_with_the_windows_dlls_can_be_picked() {
    let release = |tag: &str, asset: &str| GitHubRelease {
        tag_name: tag.to_string(),
        assets: vec![GitHubAsset {
            name: asset.to_string(),
            browser_download_url: String::new(),
            digest: None,
        }],
    };
    let releases = vec![
        release("v3.2.1", "dxvk-3.2.1.tar.gz"),
        release("native", "dxvk-native-2.7.1-steamrt-sniper.tar.gz"),
        release("v2.7.1", "dxvk-2.7.1.tar.gz"),
    ];
    assert_eq!(
        installable_versions(find_layer("dxvk").unwrap(), releases),
        ["v3.2.1", "v2.7.1"]
    );
    assert!(find_layer("../x").is_err());
}

#[test]
fn layer_assets_match_real_release_names() {
    let dxvk = LAYERS[0].matches_asset;
    assert!(dxvk("dxvk-2.7.1.tar.gz"));
    assert!(!dxvk("dxvk-native-2.7.1-steamrt-sniper.tar.gz"));
    let vkd3d = LAYERS[1].matches_asset;
    assert!(vkd3d("vkd3d-proton-2.14.1.tar.zst"));
}

#[test]
fn latest_version_dir_compares_versions_numerically() {
    let listing = ["../", "10.0.0/", "10.1.0/", "9.4.0/", "README", "?C=M;O=A"];
    assert_eq!(latest_version_dir(&listing).as_deref(), Some("10.1.0"));
    assert_eq!(latest_version_dir(&["../", "notes/"]), None);
}

#[test]
fn a_download_has_to_be_what_github_has() {
    let asset = |digest: Option<&str>| GitHubAsset {
        name: "dxvk.tar.gz".into(),
        browser_download_url: String::new(),
        digest: digest.map(String::from),
    };
    // sha256 of "abc"
    let abc = "sha256:BA7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(verify_digest(&asset(Some(abc)), b"abc").is_ok());
    assert!(verify_digest(&asset(Some(abc)), b"abd").is_err());
    assert!(verify_digest(&asset(None), b"abd").is_ok());
}
