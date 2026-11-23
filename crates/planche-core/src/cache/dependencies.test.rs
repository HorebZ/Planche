use super::*;
use crate::description::HOST;
use crate::issue::dependencies::{DependencyChange, DependencyDirection};

#[test]
fn dependency_queue_is_unique_across_endpoints_and_commits_only_confirmed_metadata() {
    let mut cache = Cache::open(":memory:").unwrap();
    let account = UserId("account".into());
    let dependent = ContentId("I_dependent".into());
    let blocker = ContentId("I_blocker".into());
    let mut record = crate::fixtures::issue_record();

    for content in [&dependent, &blocker] {
        let ItemContent::Issue { id, .. } = &mut record.content else {
            unreachable!()
        };
        id.clone_from(content);
        let version = cache.begin_issue(HOST, &account, content).unwrap();
        cache
            .finish_issue(HOST, &account, content, version, Some((&record, "body")))
            .unwrap();
    }
    let intent = IssueIntent::ChangeDependency {
        content_id: dependent.clone(),
        change: DependencyChange {
            direction: DependencyDirection::BlockedBy,
            other: blocker.clone(),
            add: true,
        },
    };
    let seq = cache.enqueue_issue(&account, &intent).unwrap();
    assert!(cache.dependency_pending(&account, &blocker).unwrap());
    assert!(cache.enqueue_issue(&account, &intent).is_err());
    let before = cache
        .issue(HOST, &account, &dependent)
        .unwrap()
        .unwrap()
        .content;
    assert!(
        matches!(&before, ItemContent::Issue { state: IssueState::Open, details, .. } if details.blocked_by == 0)
    );

    cache
        .finish_dependency_change(
            seq,
            &account,
            vec![
                DependencyCounts {
                    content: dependent.clone(),
                    blocked_by: 1,
                    blocking: 0,
                },
                DependencyCounts {
                    content: blocker.clone(),
                    blocked_by: 0,
                    blocking: 1,
                },
            ],
        )
        .unwrap();

    let after = cache
        .issue(HOST, &account, &dependent)
        .unwrap()
        .unwrap()
        .content;
    assert!(
        matches!(&after, ItemContent::Issue { state: IssueState::Open, details, .. } if details.blocked_by == 1)
    );
    assert_eq!(after.title(), before.title());
    let other = cache
        .issue(HOST, &account, &blocker)
        .unwrap()
        .unwrap()
        .content;
    assert!(matches!(other, ItemContent::Issue { details, .. } if details.blocking == 1));
    assert!(!cache.dependency_pending(&account, &blocker).unwrap());
}
