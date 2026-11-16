use super::*;

#[test]
fn manual_updates_never_replace_the_running_app() {
    assert!(matches!(
        install(b"archive", "0.1.0-alpha.9"),
        Err(Error::Update(_))
    ));
}

#[test]
fn appimage_download_is_executable_and_invalid_packages_leave_no_file() {
    let directory = tempfile::tempdir().unwrap();
    let mut header = [0u8; 20];
    header[..6].copy_from_slice(b"\x7fELF\x02\x01");
    header[8..11].copy_from_slice(b"AI\x02");
    header[18..20].copy_from_slice(&62u16.to_le_bytes());
    let path = save_at(
        &header,
        "0.1.0-alpha.9",
        UpdateKind::Appimage,
        directory.path(),
    )
    .unwrap();

    assert_eq!(fs::read(&path).unwrap(), header);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);

    header[18..20].copy_from_slice(&183u16.to_le_bytes());
    assert!(
        save_at(
            &header,
            "0.1.0-alpha.9",
            UpdateKind::Appimage,
            directory.path()
        )
        .is_err()
    );
    assert!(
        save_at(
            b"not a package",
            "0.1.0-alpha.9",
            UpdateKind::Deb,
            directory.path()
        )
        .is_err()
    );
    assert!(
        save_at(
            &header,
            "../../escape",
            UpdateKind::Appimage,
            directory.path()
        )
        .is_err()
    );
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
}
