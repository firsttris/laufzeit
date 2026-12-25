use super::*;
use crate::test_util::TestDir;

const PCI_IDS: &str = "\
1002  Advanced Micro Devices, Inc. [AMD/ATI]
\t164e  Raphael
\t73bf  Navi 21 [Radeon RX 6800]
\t\t1002 0e3a  Radeon RX 6900 XT
10de  NVIDIA Corporation
\t164e  Not this one
";

fn add(dir: &TestDir, card: &str, pci: &str, ids: (&str, &str), driver: &str) {
    let device = dir.join("devices").join(pci);
    let drivers = dir.join("drivers").join(driver);
    fs::create_dir_all(&device).unwrap();
    fs::create_dir_all(&drivers).unwrap();
    fs::write(device.join("vendor"), format!("{}\n", ids.0)).unwrap();
    fs::write(device.join("device"), format!("{}\n", ids.1)).unwrap();
    std::os::unix::fs::symlink(drivers, device.join("driver")).unwrap();
    let entry = dir.join("drm").join(card);
    fs::create_dir_all(&entry).unwrap();
    std::os::unix::fs::symlink(&device, entry.join("device")).unwrap();
}

#[test]
fn lists_cards_by_name_without_their_outputs() {
    let dir = TestDir::new("graphics-cards");
    add(
        &dir,
        "card1",
        "0000:0a:00.0",
        ("0x1002", "0x164e"),
        "amdgpu",
    );
    add(
        &dir,
        "card0",
        "0000:03:00.0",
        ("0x10de", "0x2684"),
        "nvidia",
    );
    add(
        &dir,
        "card0-DP-1",
        "0000:03:00.0-x",
        ("0x10de", "0x2684"),
        "x",
    );
    let cards = cards_in(&dir.join("drm"), PCI_IDS);
    let shown: Vec<_> = cards.iter().map(|c| (&*c.id, &*c.name, c.nvidia)).collect();
    assert_eq!(
        shown,
        [
            ("0000:03:00.0", "NVIDIA (10de:2684)", true),
            ("0000:0a:00.0", "AMD Raphael", false),
        ]
    );
}

#[test]
fn a_computer_without_any_has_none() {
    let dir = TestDir::new("no-graphics-cards");
    assert_eq!(cards_in(&dir.join("missing"), PCI_IDS), []);
}

#[test]
fn mesa_and_nvidia_are_told_in_their_own_ways() {
    let card = |nvidia| GraphicsCard {
        id: "0000:03:00.0".into(),
        name: String::new(),
        nvidia,
    };
    let has = |card: GraphicsCard, name: &str, value: &str| {
        card.env().contains(&(name.to_string(), value.to_string()))
    };
    assert!(has(card(false), "DRI_PRIME", "pci-0000_03_00_0"));
    assert!(has(card(true), "__VK_LAYER_NV_optimus", "NVIDIA_only"));
    assert!(!has(card(true), "DRI_PRIME", "pci-0000_03_00_0"));
}
