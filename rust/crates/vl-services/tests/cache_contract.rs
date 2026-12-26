use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use vl_core::settings::Settings;
use vl_services::cache::{self, human_bytes};
use vl_services::catalog::Catalog;
use vl_services::ports::PortRow;
use vl_services::store;

fn temp_root(tag: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("vl-cache-{tag}-{}-{unique}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, len: usize) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, vec![b'x'; len]).unwrap();
}

fn row(id: &str, name: &str, installed: bool) -> PortRow {
    PortRow {
        id: id.to_owned(),
        name: name.to_owned(),
        installed,
        ..Default::default()
    }
}

#[test]
fn report_groups_per_port_and_shared_caches_without_counting_saves() {
    let root = temp_root("report");
    let local = root.join("local");
    let data = root.join("data-home");
    let roaming = root.join("roaming-home");
    let settings = Settings::empty();
    fs::create_dir_all(&local).unwrap();

    // Launcher-managed download archive for an installed port.
    let archive = store::archive_dir(&local, &settings, "demo");
    write(&archive.join("demo.zip"), 50);

    // Per-port runtime cache, plus a saves folder that must never be counted.
    write(&data.join("demo/cache/shaders.bin"), 100);
    write(&data.join("demo/data/7952987A/saves/slot.bin"), 999);

    // Shared engine caches.
    write(
        &data.join("larp-epoch3-frontier/cache-v06/shaders.bin"),
        300,
    );
    write(&data.join("victory/cache/pipelines.bin"), 200);

    let rows = vec![row("demo", "Demo", true), row("other", "Other", false)];
    let report = cache::collect_in(
        &local,
        &settings,
        &Catalog::default(),
        &rows,
        &data,
        &roaming,
    );

    let demo = report.find("demo").expect("installed port is listed");
    assert_eq!(
        demo.bytes, 150,
        "archive (50) + shader cache (100), saves excluded"
    );
    assert!(demo.installed && !demo.shared);
    assert_eq!(demo.dirs.len(), 2);

    let other = report.find("other");
    assert!(other.is_none(), "ports with no cache are not listed");

    let larp = report.find("shared:larp").expect("shared LARP cache");
    assert_eq!(larp.bytes, 300);
    assert!(larp.shared);
    let victory = report.find("shared:victory").expect("shared VIctory cache");
    assert_eq!(victory.bytes, 200);
    assert_eq!(report.total_bytes, 650);
    assert_eq!(human_bytes(650), "650 B");
    assert_eq!(human_bytes(2048), "2 KB");

    // Clearing one port removes only its archive and cache, never its saves.
    let freed = cache::remove_entry(demo).unwrap();
    assert_eq!(freed, 150);
    assert!(!archive.exists());
    assert!(!data.join("demo/cache").exists());
    assert!(data.join("demo/data/7952987A/saves/slot.bin").exists());
    assert!(
        data.join("larp-epoch3-frontier/cache-v06/shaders.bin")
            .exists()
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn custom_cache_folder_and_roaming_cache_file_are_handled_safely() {
    let root = temp_root("custom");
    let local = root.join("local");
    let data = root.join("data-home");
    let roaming = root.join("roaming-home");
    fs::create_dir_all(&local).unwrap();
    let custom = root.join("chosen-cache");
    write(&custom.join("pipeline.bin"), 70);
    let mut settings = Settings::empty();
    settings.set(
        "cacheFolder",
        serde_json::Value::String(custom.to_string_lossy().into_owned()),
    );

    // Gimzzy's launcher points at its cache with cache-dir.txt.
    let gimzzy_cache = root.join("gimzzy-cache");
    write(&gimzzy_cache.join("shaders.bin"), 40);
    fs::create_dir_all(roaming.join("GimzzyLarp")).unwrap();
    fs::write(
        roaming.join("GimzzyLarp/cache-dir.txt"),
        gimzzy_cache.to_string_lossy().as_bytes(),
    )
    .unwrap();

    let rows = vec![row("gimzzy", "Gimzzy", true)];
    let report = cache::collect_in(
        &local,
        &settings,
        &Catalog::default(),
        &rows,
        &data,
        &roaming,
    );
    let larp = report
        .find("shared:larp")
        .expect("custom cache folder is shared");
    assert_eq!(larp.bytes, 70);
    let gimzzy = report.find("gimzzy").expect("gimzzy cache");
    assert_eq!(gimzzy.bytes, 40);

    // Clearing the custom folder keeps the folder itself but removes its contents.
    let freed = cache::remove_entry(larp).unwrap();
    assert_eq!(freed, 70);
    assert!(custom.is_dir());
    assert_eq!(fs::read_dir(&custom).unwrap().count(), 0);
    let freed = cache::remove_entry(gimzzy).unwrap();
    assert_eq!(freed, 40);
    assert!(gimzzy_cache.is_dir());
    assert_eq!(fs::read_dir(&gimzzy_cache).unwrap().count(), 0);

    let _ = fs::remove_dir_all(root);
}

#[test]
fn custom_cache_cleanup_refuses_folders_not_named_like_caches() {
    let root = temp_root("refuse");
    let folder = root.join("Documents");
    write(&folder.join("important.txt"), 5);
    let entry = cache::PortCache {
        id: "shared:larp".to_owned(),
        name: "LARP engine cache".to_owned(),
        installed: false,
        shared: true,
        bytes: 5,
        dirs: vec![cache::CacheDir {
            label: "Custom port cache folder".to_owned(),
            path: folder.clone(),
            bytes: 5,
            keep_root: true,
        }],
        note: String::new(),
    };
    assert!(cache::remove_entry(&entry).is_err());
    assert!(folder.join("important.txt").is_file());
    let _ = fs::remove_dir_all(root);
}
