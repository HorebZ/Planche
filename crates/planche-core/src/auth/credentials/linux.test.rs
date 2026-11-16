use super::*;

#[test]
fn unavailable_store_never_accepts_or_exposes_a_secret() {
    for error in [
        read().unwrap_err(),
        write("private-token").unwrap_err(),
        delete().unwrap_err(),
    ] {
        assert!(matches!(error, Error::Credentials(_)));
        assert!(!error.to_string().contains("private-token"));
    }
}
