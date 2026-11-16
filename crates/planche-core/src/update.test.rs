use super::*;
use serde_json::json;

fn manifest(version: &str, url: &str) -> Manifest {
    serde_json::from_value(json!({
        "version": version,
        "notes": "Alpha release",
        "platforms": { "darwin-aarch64": { "url": url, "signature": "signed" } }
    }))
    .unwrap()
}

#[test]
fn alpha_selection_observes_versions_platforms_and_https() {
    let selected = select_release(
        manifest("0.1.0-alpha.2", "https://github.com/update"),
        "0.1.0-alpha.1",
        "darwin-aarch64",
    )
    .unwrap()
    .unwrap();

    assert_eq!(selected.release.version, "0.1.0-alpha.2");
    assert!(
        select_release(
            manifest("0.1.0-alpha.1", "https://github.com/update"),
            "0.1.0-alpha.2",
            "darwin-aarch64"
        )
        .unwrap()
        .is_none()
    );
    assert!(
        select_release(
            manifest("0.1.0-alpha.2", "http://github.com/update"),
            "0.1.0-alpha.1",
            "darwin-aarch64"
        )
        .is_err()
    );
    assert!(
        select_release(
            manifest("0.1.0-alpha.2", "https://github.com/update"),
            "0.1.0-alpha.1",
            "darwin-x86_64"
        )
        .is_err()
    );
    assert!(
        select_release(
            manifest("invalid", "https://github.com/update"),
            "0.1.0-alpha.1",
            "darwin-aarch64"
        )
        .is_err()
    );
}

#[test]
fn signatures_bind_the_bytes_and_the_announced_version() {
    let bytes = include_bytes!("_fixtures/update.txt");
    let signature = include_str!("_fixtures/update.txt.sig");
    let key = include_str!("_fixtures/update.pub");

    assert!(verify(bytes, signature, key, "0.1.0-alpha.2").is_ok());
    assert!(verify(b"modified", signature, key, "0.1.0-alpha.2").is_err());
    assert!(verify(bytes, signature, key, "0.1.0-alpha.3").is_err());
    assert!(verify(bytes, signature, PUBLIC_KEY, "0.1.0-alpha.2").is_err());
    assert!(verify(bytes, "invalid", key, "0.1.0-alpha.2").is_err());
}

#[test]
fn installation_without_a_verified_download_leaves_the_app_untouched() {
    let updater = Updater::new("0.1.0-alpha.1");

    assert!(updater.install(|_| {}).is_err());
    assert_eq!(updater.status().phase, UpdatePhase::Idle);
}

#[test]
fn update_target_matches_the_current_os_and_architecture() {
    let expected_os = if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };

    assert_eq!(
        target(),
        format!(
            "{expected_os}-{}{}",
            std::env::consts::ARCH,
            match install::kind() {
                UpdateKind::Automatic => "",
                UpdateKind::Deb => "-deb",
                UpdateKind::Appimage => "-appimage",
            }
        )
    );
    assert!(
        select_release(
            manifest("0.1.0-alpha.2", "https://github.com/update"),
            "0.1.0-alpha.1",
            "linux-x86_64",
        )
        .is_err()
    );
}

#[test]
#[ignore = "release script supplies the signed updater archive"]
#[cfg(target_os = "macos")]
fn built_release_has_a_valid_signature_and_expected_bundle() {
    let archive = std::env::var("PLANCHE_RELEASE_ARCHIVE").expect("release archive");
    let version = std::env::var("PLANCHE_RELEASE_VERSION").expect("release version");
    let bytes = std::fs::read(&archive).unwrap();
    let signature = std::fs::read_to_string(format!("{archive}.sig")).unwrap();

    verify(&bytes, &signature, PUBLIC_KEY, &version).unwrap();
    let staging = tempfile::tempdir().unwrap();
    install::extract(&bytes, staging.path()).unwrap();
    install::validate(
        &staging.path().join("Planche.app"),
        &version,
        "planche-app".as_ref(),
    )
    .unwrap();

    let data = staging.path().join("Application Support");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(data.join("token"), "private-session-fixture").unwrap();
    std::fs::write(data.join("pending_mutation"), "queued-action").unwrap();
    let info_path = staging.path().join("Planche.app/Contents/Info.plist");
    let mut old_info = plist::Value::from_file(&info_path).unwrap();
    old_info.as_dictionary_mut().unwrap().insert(
        "CFBundleShortVersionString".into(),
        plist::Value::String("0.0.0-alpha.0".into()),
    );
    old_info.to_file_xml(&info_path).unwrap();
    let signed = std::process::Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(staging.path().join("Planche.app"))
        .output()
        .unwrap();
    assert!(signed.status.success());

    install::install_at(
        &bytes,
        &version,
        &staging
            .path()
            .join("Planche.app/Contents/MacOS/planche-app"),
    )
    .unwrap();

    install::validate(
        &staging.path().join("Planche.app"),
        &version,
        "planche-app".as_ref(),
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(data.join("token")).unwrap(),
        "private-session-fixture"
    );
    assert_eq!(
        std::fs::read_to_string(data.join("pending_mutation")).unwrap(),
        "queued-action"
    );
}

#[test]
fn linux_updates_never_fall_back_to_another_package_or_architecture() {
    let create = || {
        serde_json::from_value::<Manifest>(json!({
        "version": "0.1.0-alpha.2",
        "platforms": {
            "linux-x86_64-deb": {"url": "https://github.com/Planche_0.1.0-alpha.2_amd64.deb", "signature": "signed"},
            "linux-x86_64-appimage": {"url": "https://github.com/Planche_0.1.0-alpha.2_x86_64.AppImage", "signature": "signed"}
        }
    })).unwrap()
    };

    for target in ["linux-x86_64-deb", "linux-x86_64-appimage"] {
        assert!(
            select_release(create(), "0.1.0-alpha.1", target)
                .unwrap()
                .is_some()
        );
    }
    assert!(select_release(create(), "0.1.0-alpha.1", "linux-aarch64-deb").is_err());
    let mut missing_appimage = create();
    missing_appimage.platforms.remove("linux-x86_64-appimage");
    assert!(select_release(missing_appimage, "0.1.0-alpha.1", "linux-x86_64-appimage").is_err());

    let mut swapped = create();
    let deb = swapped.platforms["linux-x86_64-deb"].clone();
    swapped
        .platforms
        .insert("linux-x86_64-appimage".into(), deb);
    assert!(select_release(swapped, "0.1.0-alpha.1", "linux-x86_64-appimage").is_err());
}

#[tokio::test]
async fn interrupted_and_oversized_downloads_are_rejected() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    for response in [
        "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nshort",
        "HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n",
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 1024];
            socket.read(&mut request).unwrap();
            socket.write_all(response.as_bytes()).unwrap();
        });
        let response = Client::new()
            .get(format!("http://{address}"))
            .send()
            .await
            .unwrap();

        assert!(read_body(response, 20, |_, _| {}).await.is_err());
        server.join().unwrap();
    }
}

#[tokio::test]
async fn offline_download_does_not_become_ready_or_change_the_installation() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let updater = Updater::new("0.1.0-alpha.1");
    *updater.pending.lock().unwrap() = Some(Pending {
        release: UpdateRelease {
            version: "0.1.0-alpha.2".into(),
            notes: String::new(),
        },
        asset: Asset {
            url: format!("https://{address}/update"),
            signature: "invalid".into(),
        },
        bytes: None,
    });

    assert!(updater.download(|_| {}).await.is_err());
    assert_eq!(updater.status().phase, UpdatePhase::Error);
    assert!(updater.status().download_path.is_none());
    assert!(updater.install(|_| {}).is_err());
}

#[test]
#[ignore = "release script supplies a signed Linux package"]
#[cfg(target_os = "linux")]
fn built_release_has_valid_signature_and_expected_package() {
    let archive = std::env::var("PLANCHE_RELEASE_ARCHIVE").expect("release package");
    let version = std::env::var("PLANCHE_RELEASE_VERSION").expect("release version");
    let bytes = std::fs::read(&archive).unwrap();
    let signature = std::fs::read_to_string(format!("{archive}.sig")).unwrap();
    let kind = if archive.ends_with(".deb") {
        UpdateKind::Deb
    } else {
        UpdateKind::Appimage
    };

    verify(&bytes, &signature, PUBLIC_KEY, &version).unwrap();
    install::validate(std::path::Path::new(&archive), &bytes, &version, kind).unwrap();
}

#[test]
fn stable_versions_use_the_stable_channel_and_never_offer_a_prerelease() {
    assert_eq!(endpoint("0.1.0-alpha.9"), ALPHA_ENDPOINT);
    assert_eq!(endpoint("0.1.0"), STABLE_ENDPOINT);
    assert!(
        select_release(
            manifest("0.2.0-alpha.1", "https://github.com/update"),
            "0.1.0",
            "darwin-aarch64",
        )
        .unwrap()
        .is_none()
    );
}
