use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use vl_services::onboarding::{
    GameFolderCheck, PrivacyAnswer, check_game_folder, check_ports_folder, clean_folder_input,
    find_game_in_roots, record_privacy, save_folders, suggest_ports_folder,
};

fn temp_dir(tag: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "vl-onboarding-{tag}-{}-{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn game_dir(root: &Path) -> PathBuf {
    let game = root.join("GTA VI");
    fs::create_dir_all(&game).unwrap();
    write(&game.join("game_scarlett_master.exe"), b"fake-game-exe");
    game
}

#[test]
fn clean_folder_input_trims_quotes_whitespace_and_windows_quoted_paths() {
    assert_eq!(
        clean_folder_input("  \"C:\\Games\\GTA VI\"  \n"),
        "C:\\Games\\GTA VI"
    );
    assert_eq!(clean_folder_input("  /games/gta6  "), "/games/gta6");
    assert_eq!(clean_folder_input("\"  /games/gta6  \""), "/games/gta6");
}

#[test]
fn game_folder_checks_explain_empty_missing_files_roots_and_valid_folders() {
    assert_eq!(check_game_folder("   "), GameFolderCheck::Empty);
    assert_eq!(
        check_game_folder("   ").reason(),
        Some("Pick the folder that holds GTA VI to continue.")
    );
    assert!(!check_game_folder("   ").ready());

    let root = temp_dir("checks");
    let missing = root.join("missing");
    assert_eq!(
        check_game_folder(&missing.to_string_lossy()),
        GameFolderCheck::Missing
    );
    assert_eq!(
        check_game_folder(&missing.to_string_lossy()).reason(),
        Some("That folder does not exist.")
    );

    let file = root.join("not-a-folder.txt");
    write(&file, b"x");
    assert_eq!(
        check_game_folder(&file.to_string_lossy()),
        GameFolderCheck::NotAFolder
    );
    assert_eq!(
        check_game_folder(&file.to_string_lossy()).reason(),
        Some("That path is not a folder.")
    );

    #[cfg(windows)]
    let root_path = "C:\\";
    #[cfg(not(windows))]
    let root_path = "/";
    assert_eq!(check_game_folder(root_path), GameFolderCheck::Root);
    assert_eq!(
        check_game_folder(root_path).reason(),
        Some("Pick the folder that holds the game files, not the root of the system.")
    );

    let empty_game = root.join("empty-game");
    fs::create_dir_all(&empty_game).unwrap();
    let scan_check = check_game_folder(&empty_game.to_string_lossy());
    assert!(scan_check.ready());
    assert_eq!(scan_check.reason(), None);
    let scan = scan_check.scan().expect("ready check carries a scan");
    assert!(!scan.looks_like_game());
    assert_eq!(scan.summary(), "No GTA VI files found in this folder.");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn game_scan_detects_config_archives_executables_and_summarizes() {
    let root = temp_dir("scan");
    let game = root.join("game folder");
    write(&game.join("GAME_SCARLETT_MASTER.EXE"), b"exe");
    write(&game.join("data").join("shaders.rpf"), &[0u8; 2048]);
    write(&game.join("data").join("textures.RPF"), &[0u8; 1024]);
    write(&game.join("MicrosoftGame.config"), b"<config/>");
    write(&game.join("readme.txt"), b"readme");

    let check = check_game_folder(&game.to_string_lossy());
    let scan = check.scan().expect("valid folder is ready");
    assert!(check.ready());
    assert!(scan.looks_like_game());
    assert!(scan.has_config);
    assert_eq!(scan.rpf_count, 2);
    assert_eq!(scan.file_count, 5);
    assert_eq!(scan.total_bytes, 3 + 2048 + 1024 + 9 + 6);
    assert!(
        scan.exe
            .as_deref()
            .is_some_and(|path| path.ends_with("GAME_SCARLETT_MASTER.EXE"))
    );
    let summary = scan.summary();
    assert!(summary.contains("GAME_SCARLETT_MASTER.EXE"), "{summary}");
    assert!(summary.contains("2 .rpf"), "{summary}");
    assert!(summary.contains("5 files"), "{summary}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn game_scan_accepts_archive_only_folders_and_walks_nested_directories() {
    let root = temp_dir("scan-nested");
    let game = root.join("game");
    write(&game.join("content").join("packs").join("base.rpf"), b"rpf");
    let check = check_game_folder(&game.to_string_lossy());
    let scan = check.scan().unwrap();
    assert!(scan.looks_like_game());
    assert_eq!(scan.rpf_count, 1);
    assert!(scan.exe.is_none());

    let _ = fs::remove_dir_all(root);
}

#[test]
fn find_game_in_roots_finds_nested_matches_and_respects_skip_and_depth() {
    let root = temp_dir("find");

    let only_skipped = root.join("only-skipped");
    write(
        &only_skipped.join("Windows").join("hidden").join("GTA6.exe"),
        b"x",
    );
    assert_eq!(
        find_game_in_roots(
            std::slice::from_ref(&only_skipped),
            &["Windows"],
            Duration::from_secs(5)
        ),
        None
    );

    let found_root = root.join("found");
    let expected = found_root.join("Library").join("GTA VI");
    write(&expected.join("Default.exe"), b"x");
    assert_eq!(
        find_game_in_roots(
            &[only_skipped, found_root.clone()],
            &["Windows"],
            Duration::from_secs(5)
        ),
        Some(expected.to_string_lossy().into_owned())
    );

    let too_deep = root.join("too-deep");
    write(
        &too_deep
            .join("a")
            .join("b")
            .join("c")
            .join("d")
            .join("game_scarlett_master.exe"),
        b"x",
    );
    assert_eq!(
        find_game_in_roots(std::slice::from_ref(&too_deep), &[], Duration::from_secs(5)),
        None,
        "depth-4 files are outside the shallow search"
    );

    let shallow = too_deep.join("a").join("b").join("c");
    write(&shallow.join("game_scarlett_master.exe"), b"x");
    assert_eq!(
        find_game_in_roots(&[found_root.clone(), too_deep], &[], Duration::from_secs(5)),
        Some(
            found_root
                .join("Library")
                .join("GTA VI")
                .to_string_lossy()
                .into_owned()
        )
    );
    assert_eq!(
        find_game_in_roots(&[shallow.clone(), found_root], &[], Duration::from_secs(5)),
        Some(shallow.to_string_lossy().into_owned())
    );

    assert_eq!(
        find_game_in_roots(&[root.join("found")], &[], Duration::ZERO),
        None
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn ports_folder_validation_explains_and_accepts_a_sibling_folder() {
    let root = temp_dir("ports");
    let game = game_dir(&root);
    let game_text = game.to_string_lossy();
    let root_text = root.to_string_lossy();

    assert_eq!(
        check_ports_folder(&game_text, "  "),
        Err("Pick a folder for ports.".to_owned())
    );
    assert!(
        check_ports_folder("", &root.join("ports").to_string_lossy())
            .unwrap_err()
            .contains("Pick a valid game folder")
    );
    assert!(
        check_ports_folder(&game_text, &game.join("ports").to_string_lossy())
            .unwrap_err()
            .contains("inside your game folder")
    );
    assert!(
        check_ports_folder(&game_text, &root_text)
            .unwrap_err()
            .contains("contains your game folder")
    );
    assert_eq!(
        check_ports_folder(&game_text, &game_text).unwrap_err(),
        "The ports folder cannot be the game folder."
    );

    let sibling = root.join("ports");
    let ok = check_ports_folder(&game_text, &sibling.to_string_lossy()).unwrap();
    assert!(ok.contains("Ready"), "{ok}");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn suggest_ports_folder_uses_the_platform_workspace_default() {
    let root = temp_dir("suggest");
    let game = game_dir(&root);
    let local = root.join("local-data");
    let suggested = suggest_ports_folder(&local, &game.to_string_lossy());
    assert!(!suggested.is_empty());

    #[cfg(windows)]
    {
        let prefix = Path::new(&game).components().next().expect("drive prefix");
        assert_eq!(
            suggested.replace('/', "\\"),
            format!(
                "{}\\ViceLauncher\\ports",
                prefix.as_os_str().to_string_lossy()
            )
        );
    }
    #[cfg(not(windows))]
    {
        assert_eq!(PathBuf::from(suggested), local.join("ports"));
    }
    assert_eq!(suggest_ports_folder(&local, " "), "");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn privacy_choices_persist_and_preserve_unknown_settings() {
    let root = temp_dir("privacy");
    let unknown = json!({"futureKnob": {"keep": [1, 2, 3]}, "theme": "nord"});
    fs::write(root.join("settings.json"), unknown.to_string()).unwrap();

    let later = record_privacy(&root, PrivacyAnswer::Later).unwrap();
    assert_eq!(
        later.string("shareAskedVersion"),
        Some(env!("CARGO_PKG_VERSION"))
    );
    assert!(later.raw("shareData").and_then(Value::as_bool).is_none());
    assert!(later.raw("installId").is_none());
    assert_eq!(later.raw("futureKnob"), unknown.get("futureKnob"));

    let refused = record_privacy(&root, PrivacyAnswer::Refuse).unwrap();
    assert_eq!(refused.raw("shareData"), Some(&Value::Bool(false)));
    assert_eq!(
        refused.string("shareAskedVersion"),
        Some(env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(refused.string("theme"), Some("nord"));
    assert!(refused.raw("installId").is_none());

    let shared = record_privacy(&root, PrivacyAnswer::Share).unwrap();
    let id = shared
        .string("installId")
        .expect("share creates an install id")
        .to_owned();
    assert!(!id.trim().is_empty());
    assert_eq!(shared.raw("shareData"), Some(&Value::Bool(true)));
    assert_eq!(shared.raw("futureKnob"), unknown.get("futureKnob"));

    let again = record_privacy(&root, PrivacyAnswer::Share).unwrap();
    assert_eq!(again.string("installId"), Some(id.as_str()));
    let later_after_share = record_privacy(&root, PrivacyAnswer::Later).unwrap();
    assert_eq!(later_after_share.raw("shareData"), Some(&Value::Bool(true)));
    assert_eq!(later_after_share.string("installId"), Some(id.as_str()));

    let _ = fs::remove_dir_all(root);
}

#[test]
fn save_folders_writes_workspace_and_keeps_unknown_keys() {
    let root = temp_dir("save-folders");
    let local = root.join("local");
    fs::create_dir_all(&local).unwrap();
    let game = game_dir(&root);
    let sentinel = json!({"theme": "nord", "futureKnob": {"keep": [true, null]}});
    fs::write(local.join("settings.json"), sentinel.to_string()).unwrap();

    let bad = save_folders(
        &local,
        &root.join("missing-game").to_string_lossy(),
        &root.join("ports").to_string_lossy(),
    );
    assert!(bad.is_err());
    assert_eq!(
        serde_json::from_str::<Value>(&fs::read_to_string(local.join("settings.json")).unwrap())
            .unwrap(),
        sentinel
    );

    let custom = root.join("my ports");
    let saved = save_folders(&local, &game.to_string_lossy(), &custom.to_string_lossy()).unwrap();
    assert!(custom.is_dir());
    assert_eq!(
        saved
            .workspace_root()
            .and_then(|text| fs::canonicalize(text).ok()),
        Some(fs::canonicalize(&custom).unwrap())
    );
    assert_eq!(
        saved
            .game_folder()
            .and_then(|text| fs::canonicalize(text).ok()),
        Some(fs::canonicalize(&game).unwrap())
    );
    assert_eq!(saved.string("theme"), Some("nord"));
    assert_eq!(saved.raw("futureKnob"), sentinel.get("futureKnob"));

    let invalid_ports = game.join("inside");
    let err = save_folders(
        &local,
        &game.to_string_lossy(),
        &invalid_ports.to_string_lossy(),
    )
    .unwrap_err();
    assert!(err.contains("inside your game folder"), "{err}");
    assert!(!invalid_ports.exists());
    assert_eq!(
        serde_json::from_str::<Value>(&fs::read_to_string(local.join("settings.json")).unwrap())
            .unwrap()["futureKnob"],
        sentinel["futureKnob"]
    );

    #[cfg(not(windows))]
    {
        let default_ports = suggest_ports_folder(&local, &game.to_string_lossy());
        let saved = save_folders(&local, &game.to_string_lossy(), &default_ports).unwrap();
        assert!(Path::new(&default_ports).is_dir());
        assert!(saved.workspace_root().is_none());
        assert_eq!(saved.raw("workspaceRoot"), Some(&Value::Null));
        assert_eq!(saved.raw("futureKnob"), sentinel.get("futureKnob"));
    }

    let _ = fs::remove_dir_all(root);
}
