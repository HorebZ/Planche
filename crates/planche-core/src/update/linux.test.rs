use super::*;

#[test]
fn installation_is_refused_until_linux_packages_are_supported() {
    assert!(matches!(
        install(b"archive", "0.1.0-alpha.9"),
        Err(Error::Update(_))
    ));
}
