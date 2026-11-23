use super::*;
use crate::github::decode_allow;

fn sample(id: &str, state: &str, can_manage: bool) -> serde_json::Value {
    json!({
        "id": id, "title": "Publish API", "number": 901, "state": state, "viewerCanUpdateMetadata": can_manage,
        "url": "https://github.com/example/api/issues/901", "repository": { "nameWithOwner": "example/api" }
    })
}

fn answer(
    direction: &str,
    nodes: serde_json::Value,
    total: u32,
    end: Option<&str>,
) -> serde_json::Value {
    json!({
        "viewer": { "id": "U_viewer" },
        "node": {
            "__typename": "Issue", "id": "I_current", "viewerCanUpdateMetadata": true,
            "issueDependenciesSummary": {"totalBlockedBy": total, "totalBlocking": total},
            (direction): { "totalCount": 1, "nodes": nodes,
                "pageInfo": { "hasNextPage": end.is_some(), "endCursor": end }
            }
        }
    })
}

fn parse_page(
    data: serde_json::Value,
    direction: DependencyDirection,
    cursor: Option<&str>,
    partial: bool,
) -> Result<DependencyPage> {
    page(
        serde_json::from_value(data).unwrap(),
        &UserId("U_viewer".into()),
        &ContentId("I_current".into()),
        direction,
        cursor,
        true,
        partial,
    )
}

#[test]
fn dependency_pages_keep_visible_cross_repository_issues_and_report_hidden_ones() {
    let data = answer(
        "blockedBy",
        json!([sample("I_visible", "OPEN", true), null]),
        4,
        Some("next"),
    );
    let incoming = parse_page(data, DependencyDirection::BlockedBy, None, false).unwrap();

    assert_eq!(incoming.issues.len(), 1);
    assert_eq!(incoming.issues[0].issue.repository, "example/api");
    assert_eq!(incoming.issues[0].state, IssueState::Open);
    assert_eq!(incoming.total, 4);
    assert_eq!(incoming.next_cursor.as_deref(), Some("next"));
    assert!(incoming.inaccessible && incoming.can_manage);

    let data = answer(
        "blocking",
        json!([sample("I_closed", "CLOSED", false)]),
        1,
        None,
    );
    let outgoing = parse_page(data, DependencyDirection::Blocking, None, false).unwrap();
    assert_eq!(outgoing.issues[0].state, IssueState::Closed);
    assert!(!outgoing.inaccessible && !outgoing.issues[0].can_manage);

    let filtered = answer("blockedBy", json!([]), 3, None);
    assert!(
        parse_page(filtered, DependencyDirection::BlockedBy, None, false)
            .unwrap()
            .inaccessible
    );
    let repeated = answer("blocking", json!([]), 3, Some("next"));
    assert!(parse_page(repeated, DependencyDirection::Blocking, Some("next"), false).is_err());
}

#[test]
fn only_relationship_access_errors_can_keep_partial_response_data() {
    let data = answer(
        "blockedBy",
        json!([sample("I_visible", "OPEN", true)]),
        3,
        None,
    );
    for (path, kind, allowed) in [
        (json!(["node", "blockedBy", "nodes", 1]), "FORBIDDEN", true),
        (json!(["node", "blockedBy", "nodes", 1]), "NOT_FOUND", true),
        (json!(["node", "blocking", "nodes", 1]), "FORBIDDEN", false),
        (json!(["node", "blockedBy", "nodes", 1]), "INVALID", false),
        (json!(["node"]), "NOT_FOUND", false),
    ] {
        let body = json!({"data":data,"errors":[{"message":"access","path":path,"type":kind}]})
            .to_string();
        let result =
            decode_allow::<wire::IssueData>(&body, |error| relation_error(error, "blockedBy"));
        assert_eq!(result.is_ok(), allowed);
        if let Ok((_, _, partial)) = result {
            assert!(partial);
        }
    }
}

#[test]
fn both_directions_address_the_dependent_issue_and_require_matching_receipts() {
    let blocker = ContentId("I_blocker".into());
    let dependent = ContentId("I_dependent".into());
    let incoming = DependencyChange {
        direction: DependencyDirection::BlockedBy,
        other: blocker.clone(),
        add: true,
    };
    let outgoing = DependencyChange {
        direction: DependencyDirection::Blocking,
        other: dependent.clone(),
        add: false,
    };

    assert_eq!(
        incoming.endpoints(&dependent).unwrap(),
        (&dependent, &blocker)
    );
    assert_eq!(
        outgoing.endpoints(&blocker).unwrap(),
        (&dependent, &blocker)
    );
    assert!(incoming.endpoints(&blocker).is_err());
    let payload = || {
        serde_json::from_value(json!({
            "issue": {"id":dependent,"issueDependenciesSummary":{"blockedBy":1,"blocking":0}},
            "blockingIssue": {"id":blocker,"issueDependenciesSummary":{"blockedBy":0,"blocking":1}}
        }))
        .unwrap()
    };
    let counts = receipt(Some(payload()), &dependent, &blocker).unwrap();
    assert_eq!(counts[0].blocked_by, 1);
    assert_eq!(counts[1].blocking, 1);
    assert!(receipt(Some(payload()), &blocker, &dependent).is_err());
}
