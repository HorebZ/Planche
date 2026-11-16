use super::*;

#[test]
fn storage_failures_never_look_like_a_missing_session_or_expose_details() {
    use keyring_core::Error as StoreError;

    for failure in [
        StoreError::PlatformFailure(std::io::Error::other("private-token").into()),
        StoreError::NoStorageAccess(std::io::Error::other("private-token").into()),
        StoreError::BadEncoding(b"private-token".to_vec()),
        StoreError::BadDataFormat(
            b"private-token".to_vec(),
            std::io::Error::other("private-token").into(),
        ),
        StoreError::Invalid("private-token".into(), "private-token".into()),
        StoreError::Ambiguous(Vec::new()),
    ] {
        let error = storage_error(failure);

        assert!(matches!(error, Error::Credentials(_)));
        assert!(!error.to_string().contains("private-token"));
    }

    assert!(matches!(
        storage_error(StoreError::NoEntry),
        Error::NotSignedIn
    ));
}
