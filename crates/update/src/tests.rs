use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use super::*;

// A throwaway key made for these tests with the `minisign` program, which the release pipeline
// uses too; its private half was deleted. All signatures are over `PROGRAM`.
const PROGRAM: &[u8] = b"new program\n";
const SUM: &str = "49966562dc315090af4359c4abeba5aba782f9d1e03168fd36c697870bba2105";
const FILE: &str = "powercon-linux-x86_64.AppImage";
const PUBLIC_KEY: &str = "untrusted comment: minisign public key 17031B4BBFE754A5\nRWSlVOe/SxsDFxwFY3MO+z7/h/dHbk2oYFo+9QwclgNZzVPJWZCtASIL\n";
const GOOD: &str = "untrusted comment: signature from minisign secret key\nRUSlVOe/SxsDFzK4EOz9S7G8rATfeScjR1wok+AJumF6flJHKj/sDCETHY9VqkxtFGWfxyUu9q/jCOquyRkXeJJG/oZztqU3gwk=\ntrusted comment: file:powercon-linux-x86_64.AppImage version:26.52.02\nGgnRp8UY9KD91KU/iLALCmaD8FrBy31App+qINi7fW48SO2KVw/84556537aQzWo4j37Wq72owwce3peznT5Dg==\n";
const OLDVER: &str = "untrusted comment: signature from minisign secret key\nRUSlVOe/SxsDFzK4EOz9S7G8rATfeScjR1wok+AJumF6flJHKj/sDCETHY9VqkxtFGWfxyUu9q/jCOquyRkXeJJG/oZztqU3gwk=\ntrusted comment: file:powercon-linux-x86_64.AppImage version:26.52.01\nNAlr9+e0jJ3OsWL5NdC11kJZyi9brfHtypRbOJWcwnlnbbdLgf3zk0btNa2J/oI56BWgs4TyENg9HmPUQI8HCA==\n";
const OTHERFILE: &str = "untrusted comment: signature from minisign secret key\nRUSlVOe/SxsDFzK4EOz9S7G8rATfeScjR1wok+AJumF6flJHKj/sDCETHY9VqkxtFGWfxyUu9q/jCOquyRkXeJJG/oZztqU3gwk=\ntrusted comment: file:other-linux-x86_64.AppImage version:26.52.02\nlyMa2FEhq6UJhuvL2UK+9wFZb6IQevlUczkOiAHy0ycbnY5lnUTsHvPbbJpZe1uz6FO4nnyBWwQ7tyCWuD7DCg==\n";
const OTHERKEY: &str = "untrusted comment: signature from minisign secret key\nRUSXUOmWu8/SFrkfFDVLzy6Rv8J8EoxwRlWRI39J267w9uFri8AQFtAd06eJEC4Ve76x6WmKRwspjqTqlgl3io+NAFbV1iDfCQI=\ntrusted comment: file:powercon-linux-x86_64.AppImage version:26.52.02\nsJwGvAnKydHdClE5JeA8dztJrsjI04nrbqW0X181xRCLxEbGWkcJSRjQK57oVsRbSwK9TwTRiMtdZTBUguh6Bg==\n";
const LEGACY: &str = "untrusted comment: signature from minisign secret key\nRWSlVOe/SxsDF1PolsVHFz4+JcWxr9dtq2dJXcKzvsSgbuMx0DTXNahW3Y6cFxkvp8Peg/hxjv4h1f2Jd99WivLbBJQRZtBz7gk=\ntrusted comment: file:powercon-linux-x86_64.AppImage version:26.52.02\nI/qL6U0lUfpqB7QzseIFPD60HkDqeL6fkeYVBzZdcVw3CDfc4p8Bcl/ZstACi25JhcdMUZM5mM3fm9BXzYtRCA==\n";
type Pages = HashMap<String, (u16, Option<String>, Vec<u8>)>;

/// A server on this computer; `make` gets its address and returns the pages.
fn serve(make: impl FnOnce(&str) -> Pages) -> Updater {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let pages = make(&base);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let path = first.split(' ').nth(1).unwrap_or_default();
            let (status, location, body) = pages.get(path).cloned().unwrap_or((404, None, Vec::new()));
            let location = location.map(|l| format!("Location: {l}\r\n")).unwrap_or_default();
            let head =
                format!("HTTP/1.1 {status} x\r\n{location}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let mut stream = reader.into_inner();
            let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
        }
    });
    Updater {
        source: Source { repo: "o/r".into(), api: base.clone(), web: base },
        app: "powercon".into(),
        version: "26.52.1".into(),
        public_key: PUBLIC_KEY.into(),
    }
}

fn answer(base: &str, tag: &str, digest: &str, names: &[&str]) -> Vec<u8> {
    let assets: Vec<_> = names
        .iter()
        .map(|n| {
            serde_json::json!({"name": n, "size": PROGRAM.len(), "digest": digest,
                "browser_download_url": format!("{base}/o/r/releases/download/{tag}/{n}")})
        })
        .collect();
    serde_json::json!({"tag_name": tag, "body": "<b>notes</b>", "assets": assets}).to_string().into_bytes()
}

fn ok(body: impl Into<Vec<u8>>) -> (u16, Option<String>, Vec<u8>) {
    (200, None, body.into())
}

const LATEST: &str = "/repos/o/r/releases/latest";
const DOWNLOAD: &str = "/o/r/releases/download/26.52.02/powercon-linux-x86_64.AppImage";

/// Release 26.52.02 with this file and signature, the file behind a redirect as on GitHub.
fn release(file: &[u8], signature: &str) -> Updater {
    serve(|base| {
        let digest = format!("sha256:{SUM}");
        HashMap::from([
            (LATEST.into(), ok(answer(base, "26.52.02", &digest, &[FILE, &format!("{FILE}.minisig")]))),
            (DOWNLOAD.into(), (302, Some(format!("{base}/files/app")), Vec::new())),
            ("/files/app".into(), ok(file)),
            (format!("{DOWNLOAD}.minisig"), ok(signature)),
        ])
    })
}

fn download(updater: &Updater) -> Result<Vec<u8>> {
    let release = updater.check()?.unwrap();
    updater.download(&release, &mut |_, _| {})
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn a_newer_signed_release_is_downloaded() {
    let updater = release(PROGRAM, GOOD);
    let found = updater.check().unwrap().unwrap();
    assert_eq!((found.version.as_str(), found.notes.as_str()), ("26.52.02", "<b>notes</b>"));
    assert!(found.page.ends_with("/o/r/releases/tag/26.52.02"));
    let mut steps = Vec::new();
    assert_eq!(updater.download(&found, &mut |n, of| steps.push((n, of))).unwrap(), PROGRAM);
    assert_eq!(steps.last(), Some(&(12, 12)));
}

#[test]
fn only_a_higher_version_is_offered() {
    for running in ["26.52.2", "26.52.02", "26.52.3", "27.01.1"] {
        let mut updater = release(PROGRAM, GOOD);
        updater.version = running.into();
        assert_eq!(updater.check().unwrap(), None, "{running}");
    }
    assert_eq!(serve(|_| HashMap::new()).check().unwrap(), None);
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn a_damaged_or_wrongly_signed_file_is_refused() {
    assert!(matches!(download(&release(b"new progrum\n", GOOD)), Err(Error::Checksum(_))));
    for signature in [OLDVER, OTHERFILE, OTHERKEY, LEGACY, "", "nonsense"] {
        assert!(matches!(download(&release(PROGRAM, signature)), Err(Error::Signature(_))), "{signature}");
    }
    let large = "x".repeat(5000);
    assert!(matches!(download(&release(PROGRAM, &large)), Err(Error::Http(_))));
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn a_release_that_does_not_fit_is_refused() {
    let digest = format!("sha256:{SUM}");
    let both = [FILE, "powercon-linux-x86_64.AppImage.minisig"];
    let check = |make: &dyn Fn(&str) -> Vec<u8>| serve(|base| HashMap::from([(LATEST.into(), ok(make(base)))])).check();
    assert!(matches!(check(&|b| answer(b, "26.52.02", &digest, &[FILE])), Err(Error::NoFile(_))));
    assert!(matches!(check(&|b| answer(b, "26.52.02", &digest, &[])), Err(Error::NoFile(_))));
    for missing in ["", "md5:abc", "sha256:12"] {
        assert!(matches!(check(&|b| answer(b, "26.52.02", missing, &both)), Err(Error::Format(_))), "{missing}");
    }
    for tag in ["v26.52.02", "26.52.2", "99", "26.52.02/..", "26.52.+2"] {
        assert!(matches!(check(&|b| answer(b, tag, &digest, &both)), Err(Error::Format(_))), "{tag}");
    }
    assert!(matches!(check(&|_| answer("https://evil.example", "26.52.02", &digest, &both)), Err(Error::Format(_))));
    assert!(matches!(check(&|_| b"{".to_vec()), Err(Error::Format(_))));
    assert!(matches!(check(&|_| vec![b' '; 2 << 20]), Err(Error::Http(_))));
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn foreign_addresses_are_not_asked() {
    let digest = format!("sha256:{SUM}");
    for to in [
        "https://evil.example/app",
        "https://githubusercontent.com.evil.example/app",
        "https://evilgithubusercontent.com/app",
        "http://objects.githubusercontent.com/app",
        "/files/app",
    ] {
        let updater = serve(|base| {
            HashMap::from([
                (LATEST.into(), ok(answer(base, "26.52.02", &digest, &[FILE, &format!("{FILE}.minisig")]))),
                (DOWNLOAD.into(), (302, Some(to.to_string()), Vec::new())),
            ])
        });
        let found = updater.check().unwrap().unwrap();
        let error = updater.download(&found, &mut |_, _| {}).unwrap_err().to_string();
        assert!(error.contains("refusing"), "{to}: {error}");
    }
    let mut remote = serve(|_| HashMap::new());
    remote.source.api = "http://example.com".into();
    assert!(remote.check().unwrap_err().to_string().contains("refusing"));
}

#[test]
fn the_swap_replaces_the_file_or_leaves_it() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("app");
    std::fs::write(&app, "old").unwrap();
    install(&app, b"new").unwrap();
    assert_eq!(std::fs::read(&app).unwrap(), b"new");
    assert_eq!(std::fs::read(dir.path().join("app.old")).unwrap(), b"old");
    cleanup(&app);
    assert!(!dir.path().join("app.old").exists());

    // Every aside name taken by a folder: the swap fails.
    for name in std::iter::once("app.old".to_string()).chain((1..=9).map(|n| format!("app.old{n}"))) {
        std::fs::create_dir_all(dir.path().join(name).join("busy")).unwrap();
    }
    assert!(matches!(install(&app, b"newer"), Err(Error::Io(_))));
    assert_eq!(std::fs::read(&app).unwrap(), b"new");
    assert!(!dir.path().join(format!("app.new{}", std::process::id())).exists());

    let left = std::fs::File::create(dir.path().join("app.new7")).unwrap();
    left.set_modified(std::time::SystemTime::now() - Duration::from_secs(2 * 3600)).unwrap();
    std::fs::write(dir.path().join("app.news"), "not ours").unwrap();
    cleanup(&app);
    assert!(!dir.path().join("app.new7").exists());
    assert!(dir.path().join("app.news").exists());
}

#[test]
fn cleanup_leaves_the_files_of_a_running_install() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["app.old", "app.new7"] {
        std::fs::write(dir.path().join(name), "needed").unwrap();
    }
    cleanup(&dir.path().join("app"));
    assert!(dir.path().join("app.old").exists() && dir.path().join("app.new7").exists());
}

/// Answers one request with six bytes, one after each pause, then holds the connection without a word.
fn fetch_slowly(pause: Duration, length: usize) -> Result<Vec<u8>> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut stream = listener.accept().unwrap().0;
        let _ = write!(stream, "HTTP/1.1 200 x\r\nContent-Length: {length}\r\n\r\n");
        for _ in 0..6 {
            std::thread::sleep(pause);
            let _ = stream.write_all(b"x");
        }
        std::thread::sleep(Duration::from_secs(20));
    });
    let mut updater = serve(|_| HashMap::new());
    updater.source.web = base.clone();
    updater.fetch(&format!("{base}/file"), 100, Duration::from_secs(15), &mut |_| {})
}

#[test]
fn a_slow_download_goes_on_and_a_stalled_one_ends() {
    // Longer than `STALLED` in all, but never silent for that long.
    assert_eq!(fetch_slowly(STALLED / 4, 6).unwrap(), b"xxxxxx");
    let start = std::time::Instant::now();
    assert!(matches!(fetch_slowly(Duration::ZERO, 7), Err(Error::Http(_))));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
#[cfg(target_os = "linux")]
fn only_the_own_appimage_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let image = root.join("app.AppImage");
    let mount = root.join("mount");
    std::fs::write(&image, "x").unwrap();
    std::fs::create_dir(&mount).unwrap();
    let env = Environment { exe: mount.join("app"), appimage: Some(image.clone()), appdir: Some(mount) };
    assert_eq!(target(&env).unwrap(), image);
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2, "the probe is gone");

    let inherited = Environment { exe: "/home/x/powerCon/target/debug/powercon".into(), ..env.clone() };
    assert!(matches!(target(&inherited), Err(Error::DevelopmentBuild)));
    let installed = Environment { exe: "/usr/bin/powercon".into(), ..env.clone() };
    assert!(matches!(target(&installed), Err(Error::SystemInstall)));
    let bare = Environment { exe: root.join("powercon"), ..Environment::default() };
    assert!(matches!(target(&bare), Err(Error::NotAnAppImage)));

    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555)).unwrap();
    let locked = target(&env);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(locked, Err(Error::ReadOnly(_))));
}
