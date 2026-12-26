use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest as _, Sha256};
use vl_core::recipe::{Recipe, SourceSpec};
use vl_core::settings::Settings;
use vl_services::install::prefetch;
use vl_services::progress::Reporter;

fn temp_dir(tag: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("vl-prefetch-{tag}-{}-{unique}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_reporter() -> (
    Reporter,
    std::sync::mpsc::Receiver<vl_services::progress::AppEvent>,
) {
    let (tx, rx) = channel();
    (Reporter::new(tx, "prefetch-test", None), rx)
}

#[test]
fn prefetch_rejects_manual_recipes_without_marking_installed() {
    let root = temp_dir("manual");
    let recipe = Recipe {
        id: "manual".to_owned(),
        source: SourceSpec {
            kind: "manual".to_owned(),
            ..Default::default()
        },
        ..Default::default()
    };
    let (reporter, _rx) = make_reporter();
    let error = prefetch(&root, &Settings::empty(), "manual", &recipe, &reporter)
        .expect_err("manual ports have no automatic download");
    assert!(error.contains("no automatic download"), "{error}");
    let port = root.join("ports").join("manual");
    assert!(
        !port.join("state.json").exists(),
        "prefetch must not install"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn prefetch_url_downloads_and_verifies_archive_without_extracting_or_installing() {
    let body = b"zip-bytes-not-extracted-by-prefetch";
    let digest = Sha256::digest(body)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 2048];
        let _ = stream.read(&mut request);
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        stream.write_all(body).unwrap();
        stream.flush().unwrap();
    });

    let root = temp_dir("url");
    let recipe = Recipe {
        id: "demo".to_owned(),
        source: SourceSpec {
            kind: "url".to_owned(),
            url: format!("http://{address}/demo.zip"),
            sha256: digest,
            ..Default::default()
        },
        ..Default::default()
    };
    let (reporter, _rx) = make_reporter();
    let message = prefetch(&root, &Settings::empty(), "demo", &recipe, &reporter)
        .expect("local URL download succeeds");
    server.join().unwrap();
    assert!(message.contains("Downloaded demo.zip"), "{message}");
    assert!(
        message.contains("once the required runtime packs are ready"),
        "{message}"
    );

    let port = root.join("ports").join("demo");
    let archive = port.join("archive").join("demo.zip");
    assert_eq!(fs::read(&archive).unwrap(), body);
    assert!(
        !port.join("state.json").exists(),
        "prefetch must not install"
    );
    assert!(
        fs::read_dir(port.join("app")).unwrap().next().is_none(),
        "prefetch must not extract into app"
    );

    // A verified archive is reused without another network request (the test server has exited).
    let (reporter, _rx) = make_reporter();
    let again = prefetch(&root, &Settings::empty(), "demo", &recipe, &reporter)
        .expect("cached verified archive is reused");
    assert!(again.contains("Downloaded demo.zip"), "{again}");
    let _ = fs::remove_dir_all(root);
}
