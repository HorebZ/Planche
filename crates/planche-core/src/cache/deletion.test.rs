use super::*;
use crate::description::HOST;
use crate::domain::{RepositoryIssueFilter, RepositoryIssueState};
use crate::fixtures::issue_record;
use crate::github::{fixtures::PROJECT_META, ops::decode_project_meta};

#[test]
fn confirmed_issue_deletion_clears_all_contexts_and_rejects_stale_network_data() {
    let mut cache = Cache::open(":memory:").unwrap();
    let account = UserId("A".into());
    let issue = issue_record();
    let ItemContent::Issue { id, .. } = &issue.content else {
        unreachable!()
    };
    let meta = decode_project_meta(PROJECT_META).unwrap();
    let card = Item {
        id: ItemId("PVTI_issue".into()),
        archived: false,
        updated_at: "now".into(),
        single_selects: vec![],
        content: issue.content.clone(),
    };
    let mut second = meta.clone();
    second.id = ProjectId("PVT_other".into());
    second.number += 1;
    second.fields.clear();
    second.views.clear();
    let other_card = Item {
        id: ItemId("PVTI_other".into()),
        ..card.clone()
    };
    cache.activate_account(&account).unwrap();
    cache.write_snapshot(&meta, &[card.clone()], true).unwrap();
    cache.write_snapshot(&second, &[other_card], false).unwrap();

    let revision = cache.begin_issue(HOST, &account, id).unwrap();
    cache
        .finish_issue(HOST, &account, id, revision, Some((&issue, "Original")))
        .unwrap();
    let stale_issue = cache.begin_issue(HOST, &account, id).unwrap();
    let stale_description = cache.begin_description(HOST, &account, id).unwrap();

    let filter = RepositoryIssueFilter {
        state: RepositoryIssueState::All,
        milestone: None,
        labels: vec![],
    };
    let repo_key = repository_issues::filter_key(&filter);
    let repo_rev = cache
        .begin_repository_data(&account, "R_1", &repo_key)
        .unwrap();
    let issue_rev = cache.issue_revision().unwrap();
    let page = RepositoryIssues {
        issues: vec![issue.content.clone()],
        columns: vec![],
        next_cursor: None,
        complete: true,
        fetched_at: "now".into(),
    };
    cache
        .finish_repository_issues(
            &account,
            "R_1",
            &filter,
            (repo_rev, issue_rev),
            None,
            page.clone(),
        )
        .unwrap();

    let link = Intent::AddExisting {
        project_id: meta.id.clone(),
        item_id: ItemId(format!("existing:{id}")),
        content_id: id.clone(),
        status: None,
        linked_item_id: None,
    };
    cache.enqueue(&link).unwrap();
    cache
        .enqueue_issue(
            &account,
            &IssueIntent::UpdateBody {
                content_id: id.clone(),
                body: "Pending edit".into(),
            },
        )
        .unwrap();
    cache.finish_issue_deletion(id).unwrap();

    assert!(cache.enqueue(&link).is_err());
    assert!(cache.intents(&meta.id).unwrap().is_empty());
    assert!(cache.issue_intents(&account).unwrap().is_empty());
    assert!(cache.snapshot(&second.id).unwrap().unwrap().1.is_empty());
    assert!(
        cache
            .repository_issues(&account, "R_1", &filter)
            .unwrap()
            .unwrap()
            .issues
            .is_empty()
    );
    cache.write_snapshot(&meta, &[card], true).unwrap();
    assert!(cache.snapshot(&meta.id).unwrap().unwrap().1.is_empty());
    assert!(
        cache
            .finish_issue(HOST, &account, id, stale_issue, Some((&issue, "Stale")))
            .unwrap()
            .is_none()
    );
    assert!(
        cache
            .finish_description(HOST, &account, id, stale_description, Some("Stale"))
            .unwrap()
            .is_none()
    );
    assert!(
        cache
            .finish_repository_issues(&account, "R_1", &filter, (repo_rev, issue_rev), None, page)
            .unwrap()
            .unwrap()
            .issues
            .is_empty()
    );
}
