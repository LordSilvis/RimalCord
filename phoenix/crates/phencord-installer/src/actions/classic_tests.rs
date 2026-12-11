use std::fs;
use std::path::{Path, PathBuf};

use super::classic::*;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rc-classic-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// reads a file back out of the asar the same way electron does
fn read_asar(buf: &[u8], file: &str) -> String {
    let u = |i: usize| u32::from_le_bytes(buf[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(u(0), 4);
    let header_size = u(4);
    let json_len = u(12);
    let header: serde_json::Value = serde_json::from_slice(&buf[16..16 + json_len]).unwrap();
    let e = &header["files"][file];
    let off: usize = e["offset"].as_str().unwrap().parse().unwrap();
    let size = e["size"].as_u64().unwrap() as usize;
    let base = 8 + header_size;
    String::from_utf8(buf[base + off..base + off + size].to_vec()).unwrap()
}

#[test]
fn asar_loads_our_patcher() {
    let asar = build_app_asar(Path::new("/home/a \"b\"/Rimalcord/dist/patcher.js"));
    assert_eq!(
        read_asar(&asar, "index.js"),
        r#"require("/home/a \"b\"/Rimalcord/dist/patcher.js")"#
    );
    assert!(read_asar(&asar, "package.json").contains("\"main\": \"index.js\""));
}

#[test]
fn newest_app_folder_wins() {
    let root = tmp("squirrel");
    for v in ["app-1.0.9001", "app-1.0.9187", "app-1.0.9050"] {
        fs::create_dir_all(root.join(v).join("resources")).unwrap();
        fs::write(root.join(v).join("resources/app.asar"), b"x").unwrap();
    }
    let got = newest_app_resources(&root).unwrap();
    assert!(got.ends_with("app-1.0.9187/resources"), "{}", got.display());
    assert!(is_valid_resources(&got) && !is_patched_resources(&got));
    let _ = fs::remove_dir_all(&root);
}

#[cfg(not(target_os = "windows"))]
#[test]
fn finds_linux_installs_in_home() {
    let home = tmp("home");
    let res = home.join(".local/share/discord-canary/resources");
    fs::create_dir_all(&res).unwrap();
    fs::write(res.join("app.asar"), b"x").unwrap();
    let res2 = home.join(".config/discord/app-0.0.80/resources");
    fs::create_dir_all(&res2).unwrap();
    fs::write(res2.join("app.asar"), b"x").unwrap();
    fs::write(res2.join("_app.asar"), b"x").unwrap();
    let list = find_installs_in(home.to_str().unwrap());
    let mine: Vec<_> = list
        .iter()
        .filter(|i| i.path.starts_with(home.to_str().unwrap()))
        .collect();
    assert_eq!(mine.len(), 2);
    assert!(mine
        .iter()
        .any(|i| i.label == "Discord Canary" && !i.is_patched));
    assert!(mine.iter().any(|i| i.label == "Discord" && i.is_patched));
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn remove_everything_only_touches_our_folders() {
    use super::purge::is_our_folder;
    assert!(is_our_folder(Path::new("/home/u/.config/Rimalcord")));
    assert!(is_our_folder(Path::new("/home/u/AppData/Local/RimalcordPhoenix")));
    assert!(is_our_folder(Path::new("/home/u/.local/share/rimalcord-phoenix")));
    assert!(!is_our_folder(Path::new("/home/u")));
    assert!(!is_our_folder(Path::new("/home/u/.config")));
    assert!(!is_our_folder(Path::new("/")));
}
