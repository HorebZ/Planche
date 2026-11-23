use super::*;

#[test]
fn replacement_does_not_overwrite_a_different_parent() {
    let target = ContentId("target".into());
    let previous = ContentId("previous".into());
    let different = ContentId("different".into());

    assert_eq!(replacement(&target, None, None).unwrap(), Some(false));
    assert_eq!(
        replacement(&target, Some(&previous), Some(&previous)).unwrap(),
        Some(true)
    );
    assert_eq!(
        replacement(&target, Some(&target), Some(&previous)).unwrap(),
        None
    );
    assert!(replacement(&target, Some(&different), Some(&previous)).is_err());
    assert!(replacement(&target, Some(&previous), None).is_err());
}

#[test]
fn sub_issue_pages_keep_server_order_and_progress_including_hidden_children() {
    let account = UserId("account".into());
    let parent = ContentId("parent".into());
    let reference = |id: &str, number: u32| {
        json!({
            "id": id, "title": id, "number": number,
            "url": format!("https://github.com/owner/repo/issues/{number}"),
            "repository": { "nameWithOwner": "owner/repo" }
        })
    };
    let page = || {
        serde_json::from_value(json!({
            "viewer": { "id": "account" },
            "node": {
                "__typename": "Issue", "id": "parent",
                "viewerCanUpdate": true, "parent": reference("grandparent", 10),
                "subIssuesSummary": { "completed": 2, "total": 6 },
                "subIssues": {
                    "nodes": [reference("newer", 8), null, reference("older", 2)],
                    "pageInfo": { "hasNextPage": true, "endCursor": "next" }
                }
            }
        }))
        .unwrap()
    };

    let loaded = sub_issue_page(page(), &account, &parent, Some("previous"), false).unwrap();

    assert_eq!(
        loaded
            .children
            .iter()
            .map(|issue| issue.number)
            .collect::<Vec<_>>(),
        [8, 2]
    );
    assert_eq!(loaded.parent.unwrap().number, 10);
    assert_eq!((loaded.summary.completed, loaded.summary.total), (2, 6));
    assert!(!loaded.can_manage);
    assert_eq!(loaded.next_cursor.as_deref(), Some("next"));
    assert!(sub_issue_page(page(), &account, &parent, Some("next"), true).is_err());
    assert!(sub_issue_page(page(), &UserId("other".into()), &parent, None, true).is_err());
}
