use std::process::Command;

use super::*;
use crate::auth::{self, oauth, session};
use crate::domain::UserId;

#[test]
#[ignore = "requires an isolated, unlocked Secret Service and PLANCHE_TEST_SECRET_SERVICE=1"]
fn session_survives_process_restarts_and_sign_out() {
    assert_eq!(
        std::env::var("PLANCHE_TEST_SECRET_SERVICE").as_deref(),
        Ok("1")
    );
    assert!(std::env::var_os("PLANCHE_TOKEN").is_none());

    if let Ok(phase) = std::env::var("PLANCHE_TEST_SECRET_SERVICE_PHASE") {
        match phase.as_str() {
            "save-pat" | "save-oauth" => {
                let personal = phase == "save-oauth";
                let mut saved =
                    session::Session::plain(if personal { "gho_test" } else { "pat-test" }.into());
                saved.user_id = Some(UserId("test-account".into()));
                saved.restricted_oauth = personal;

                session::save(saved).unwrap();
            }
            "read-pat" => assert_eq!(auth::load_token().unwrap(), "pat-test"),
            "attach-app" => {
                let mut app = session::Session::github_app(oauth::Tokens {
                    client_id: "test-client".into(),
                    access_token: "ghu_test".into(),
                    refresh_token: "ghr_test".into(),
                    expires_at: 28800,
                    refresh_expires_at: 15897600,
                });
                app.user_id = Some(UserId("test-account".into()));

                session::attach("gho_test", app).unwrap();
            }
            "read-oauth" => {
                assert_eq!(auth::load_token().unwrap(), "gho_test");
                assert_eq!(
                    session::connection("gho_test"),
                    Some((true, Some("ghu_test".into())))
                );
                assert!(read().unwrap().contains("ghr_test"));
            }
            "sign-out" => session::clear().unwrap(),
            "signed-out" => {
                assert!(matches!(auth::load_token(), Err(Error::NotSignedIn)));
                session::clear().unwrap();
            }
            _ => panic!("unknown test phase"),
        }

        return;
    }

    // Never replace a real session if this opt-in test is run outside its disposable bus.
    assert!(matches!(read(), Err(Error::NotSignedIn)));

    for phase in [
        "save-pat",
        "read-pat",
        "save-oauth",
        "attach-app",
        "read-oauth",
        "sign-out",
        "signed-out",
    ] {
        let result = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "auth::credentials::backend::integration_tests::session_survives_process_restarts_and_sign_out"])
            .env("PLANCHE_TEST_SECRET_SERVICE_PHASE", phase)
            .output()
            .unwrap();

        assert!(
            result.status.success(),
            "phase {phase} failed: {}",
            String::from_utf8_lossy(&result.stdout)
        );
    }

    assert!(matches!(read(), Err(Error::NotSignedIn)));
}

#[test]
#[ignore = "requires an inaccessible Secret Service and PLANCHE_TEST_SECRET_SERVICE=1"]
fn inaccessible_service_refuses_all_operations() {
    assert_eq!(
        std::env::var("PLANCHE_TEST_SECRET_SERVICE").as_deref(),
        Ok("1")
    );

    assert!(matches!(read(), Err(Error::Credentials(_))));
    assert!(matches!(write("test-secret"), Err(Error::Credentials(_))));
    assert!(matches!(delete(), Err(Error::Credentials(_))));
}
