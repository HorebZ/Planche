use super::*;
use crate::issue::dependencies::{DependencyIssue, DependencyPage};
use crate::issue::sub_issues::RelatedIssue;

#[test]
fn dependency_classification_prioritizes_close_and_verification_before_open_blockers() {
    assert_eq!(classification(true, false, 2, 3), DependencyStatus::Closed);
    assert_eq!(
        classification(false, false, 2, 3),
        DependencyStatus::Unverified
    );
    assert_eq!(
        classification(false, true, 2, 3),
        DependencyStatus::Blocked { open_blockers: 2 }
    );
    assert_eq!(
        classification(false, true, 0, 3),
        DependencyStatus::Assigned { assignees: 3 }
    );
    assert_eq!(
        classification(false, true, 0, 0),
        DependencyStatus::Available
    );
}

fn first_page(total: u32) -> wire::DependencyBoardIssue {
    serde_json::from_value(json!({
        "id":"issue", "state":"OPEN", "assignees":{"totalCount":1},
        "issueDependenciesSummary":{"totalBlockedBy":total},
        "blockedBy":{
            "totalCount":total,
            "nodes":[{"id":"closed-blocker","state":"CLOSED"}],
            "pageInfo":{"endCursor":"next","hasNextPage":true},
        }
    }))
    .unwrap()
}

fn blocker(state: IssueState) -> DependencyIssue {
    DependencyIssue {
        issue: RelatedIssue {
            id: ContentId("outside-view".into()),
            repository: "another/project".into(),
            number: 9,
            title: "An external blocker".into(),
            url: "https://github.com/another/project/issues/9".into(),
        },
        state,
        can_manage: false,
    }
}

#[tokio::test]
async fn dependency_pagination_checks_blockers_outside_the_view_and_requires_the_full_count() {
    for (total, state, expected) in [
        (
            2,
            IssueState::Open,
            DependencyStatus::Blocked { open_blockers: 1 },
        ),
        (
            2,
            IssueState::Closed,
            DependencyStatus::Assigned { assignees: 1 },
        ),
        (3, IssueState::Open, DependencyStatus::Unverified),
    ] {
        let status = classify(first_page(total), |id, cursor| {
            assert_eq!(id.as_str(), "issue");
            assert_eq!(cursor, "next");
            std::future::ready(Ok(DependencyPage {
                issues: vec![blocker(state)],
                total,
                inaccessible: false,
                next_cursor: None,
                can_manage: false,
            }))
        })
        .await
        .unwrap();
        assert_eq!(status, expected);
    }
}

#[tokio::test]
async fn missing_or_interrupted_dependency_pages_cannot_confirm_that_an_issue_is_unblocked() {
    let hidden = classify(first_page(2), |_, _| {
        std::future::ready(Ok(DependencyPage {
            issues: vec![blocker(IssueState::Closed)],
            total: 2,
            inaccessible: true,
            next_cursor: None,
            can_manage: false,
        }))
    })
    .await
    .unwrap();
    assert_eq!(hidden, DependencyStatus::Unverified);

    let offline = classify(first_page(2), |_, _| {
        std::future::ready(Err(Error::Network("offline".into())))
    })
    .await;
    assert!(matches!(offline, Err(Error::Network(_))));
}
