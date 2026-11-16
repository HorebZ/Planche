use super::*;

#[test]
fn data_directory_preserves_the_platform_default() {
    let directory = data_dir_from(Some("/home/person".into()), None).unwrap();
    let expected = if cfg!(target_os = "macos") {
        "/home/person/Library/Application Support/dev.planche.app"
    } else {
        "/home/person/.local/share/dev.planche.app"
    };

    assert_eq!(directory, PathBuf::from(expected));
    assert!(data_dir_from(None, None).is_err());
    assert!(data_dir_from(Some("".into()), None).is_err());
    assert!(data_dir_from(Some("relative/home".into()), None).is_err());
}

#[test]
fn xdg_data_override_is_absolute_and_linux_only() {
    let home = Some(PathBuf::from("/home/person"));
    let default = data_dir_from(home.clone(), None).unwrap();

    for value in ["", "relative/data"] {
        assert_eq!(
            data_dir_from(home.clone(), Some(value.into())).unwrap(),
            default
        );
    }

    let custom = data_dir_from(home, Some("/data/person".into())).unwrap();

    if cfg!(target_os = "linux") {
        assert_eq!(custom, PathBuf::from("/data/person/dev.planche.app"));
        assert_eq!(
            data_dir_from(None, Some("/data/person".into())).unwrap(),
            custom
        );
    } else {
        assert_eq!(custom, default);
        assert!(data_dir_from(None, Some("/data/person".into())).is_err());
    }
}
