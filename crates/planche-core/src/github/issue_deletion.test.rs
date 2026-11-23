use super::*;

#[test]
fn verification_accepts_only_an_absent_issue_in_the_same_accessible_repository() {
    let content = ContentId("I_1".into());
    let probe = IssueDeletionProbe {
        repository_id: "R_1".into(),
        repository_permission: Some("ADMIN".into()),
    };
    let response = |permission: &str, issue| wire::IssueDeletionVerification {
        id: "R_1".into(),
        viewer_permission: Some(permission.into()),
        has_issues_enabled: true,
        issue,
    };

    assert!(verified_absent(response("ADMIN", serde_json::Value::Null), &content, &probe).unwrap());
    assert!(!verified_absent(response("ADMIN", json!({"id": "I_1"})), &content, &probe).unwrap());
    assert!(verified_absent(response("READ", serde_json::Value::Null), &content, &probe).is_err());
    assert!(verified_absent(response("ADMIN", json!({"id": "I_2"})), &content, &probe).is_err());
}

#[test]
fn the_issue_not_found_path_is_distinct_from_an_inaccessible_repository() {
    let reply = |path| {
        json!({
            "data": { "viewer": {"id": "U_1"}, "node": {"issue": null} },
            "errors": [{"message": "Issue does not exist", "type": "NOT_FOUND", "path": path}]
        })
        .to_string()
    };

    let allow: &[&[&str]] = &[&["node", "issue"], &["target"]];
    assert!(
        crate::github::decode_with_missing::<wire::IssueData>(
            &reply(json!(["node", "issue"])),
            allow
        )
        .is_ok()
    );
    assert!(
        crate::github::decode_with_missing::<wire::IssueData>(&reply(json!(["node"])), allow)
            .is_err()
    );
    assert!(
        crate::github::decode_with_missing::<wire::IssueData>(
            &reply(json!(["node", "issue"])),
            &[]
        )
        .is_err()
    );
}
