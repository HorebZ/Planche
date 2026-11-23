use super::*;

fn page(
    owner: &str,
    permission: bool,
    fields: serde_json::Value,
    values: serde_json::Value,
) -> wire::IssueData {
    serde_json::from_value(json!({
        "viewer": { "id": "viewer" },
        "node": {
            "__typename": "Issue", "id": "issue", "viewerCanUpdateMetadata": permission,
            "repository": { "owner": { "__typename": owner, "id": "O1", "login": "workspace" }, "issueFields": fields },
            "issueFieldValues": values,
        },
    })).unwrap()
}

#[tokio::test]
async fn organization_priority_joins_real_fields_and_values_by_id_across_pages() {
    let account = UserId("viewer".into());
    let content = ContentId("issue".into());
    let source = load(&account, true, &content, |after, values_after, fields, values| {
        assert!(fields && values_after.is_none());
        let next = after.is_none();
        assert_eq!(values, next);
        let field = if next {
            json!({ "id":"F1", "name":"Renamed priority", "options":[{ "id":"O1", "name":"Urgent", "color":"RED" }] })
        } else {
            json!({ "id":"F2", "name":"Release", "options":[{ "id":"O2", "name":"Later", "color":"BLUE" }] })
        };
        let fields = json!({
            "nodes":[{}, field],
            "pageInfo":{"hasNextPage":next,"endCursor":next.then_some("next")},
        });
        let values = if next {
            json!({
                "nodes":[{ "field":{"id":"F2"}, "optionId":"O2" }],
                "pageInfo":{"hasNextPage":false,"endCursor":null},
            })
        } else {
            serde_json::Value::Null
        };
        std::future::ready(Ok(page("Organization", true, fields, values)))
    }).await.unwrap().unwrap();

    assert_eq!(source.owner, "workspace");
    assert!(source.can_update);
    assert_eq!(source.fields[0].name, "Renamed priority");
    assert!(source.fields[0].selected.is_none());
    assert_eq!(source.fields[1].selected.as_ref().unwrap().as_str(), "O2");
    assert!(
        source
            .validate(&FieldId("F1".into()), Some(&OptionId("O2".into())))
            .is_err()
    );
}

#[tokio::test]
async fn metadata_rights_are_required_and_personal_issues_have_no_organization_source() {
    let account = UserId("viewer".into());
    let content = ContentId("issue".into());

    for (owner, can_write, permitted) in [
        ("Organization", true, false),
        ("Organization", false, true),
        ("User", true, true),
    ] {
        let source = load(&account, can_write, &content, |_, _, _, _| {
            std::future::ready(Ok(page(
                owner,
                permitted,
                serde_json::Value::Null,
                serde_json::Value::Null,
            )))
        })
        .await
        .unwrap();

        if owner == "Organization" {
            let source = source.unwrap();
            assert!(!source.can_update);
            assert!(source.fields.is_empty());
        } else {
            assert!(source.is_none());
        }
    }
}
