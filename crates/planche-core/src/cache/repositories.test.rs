use super::*;

#[test]
fn repository_migration_preserves_existing_account_data_and_issue_actions() {
    let conn = Connection::open_in_memory().unwrap();
    for (index, migration) in MIGRATIONS[..8].iter().enumerate() {
        // Schema 4 already includes complete; schema 5 only covers its older variant.
        if index != 4 {
            conn.execute_batch(migration).unwrap();
        }
    }
    conn.pragma_update(None, "user_version", 8).unwrap();
    let mut cache = Cache {
        conn,
        pinned_account: None,
    };
    let account = UserId("A".into());
    cache.set("account_id", "A").unwrap();
    let intent = IssueIntent::SetAssignees {
        content_id: ContentId("I_1".into()),
        add: vec![],
        remove: vec![],
    };
    cache.conn.execute(
        "INSERT INTO pending_mutation (account_id, content_id, intent, created_at) VALUES (?1, ?2, ?3, 'saved')",
        params![account.as_str(), intent.content_id().as_str(), serde_json::to_string(&intent).unwrap()],
    ).unwrap();
    let seq = cache.conn.last_insert_rowid();

    migrate(&mut cache.conn).unwrap();
    migrate(&mut cache.conn).unwrap();

    assert_eq!(cache.get("account_id").unwrap().as_deref(), Some("A"));
    assert!(cache.selected_repositories(&account).unwrap().is_empty());
    assert_eq!(cache.claim_issue(&account).unwrap().unwrap().seq, seq);
    assert_eq!(cache.issue_intents(&account).unwrap(), [intent]);
}

#[test]
fn queued_and_confirmed_label_deltas_reconcile_loaded_repository_filters() {
    use crate::domain::{RepositoryIssueFilter, RepositoryIssueState, RepositoryIssues};

    let mut cache = Cache::open(":memory:").unwrap();
    let account = UserId("label-account".into());
    let old = Label {
        id: Some("L_old".into()),
        name: "bug".into(),
        color: "d73a4a".into(),
    };
    let new = Label {
        id: Some("L_new".into()),
        name: "docs".into(),
        color: "0075ca".into(),
    };
    let mut issue = crate::fixtures::issue_record();
    let ItemContent::Issue { id, labels, .. } = &mut issue.content else {
        unreachable!()
    };
    let content = id.clone();
    labels.push(old.clone());
    let repo = "R_label-test";
    let all = RepositoryIssueFilter {
        state: RepositoryIssueState::All,
        milestone: None,
        labels: vec![],
    };
    let bug = RepositoryIssueFilter {
        labels: vec![old.name.clone(), "enhancement".into()],
        ..all.clone()
    };
    let docs = RepositoryIssueFilter {
        labels: vec![new.name.clone()],
        ..all.clone()
    };
    let revision = cache
        .begin_issue(crate::description::HOST, &account, &content)
        .unwrap();
    cache
        .finish_issue(
            crate::description::HOST,
            &account,
            &content,
            revision,
            Some((&issue, "")),
        )
        .unwrap();

    for (filter, issues) in [
        (&all, vec![issue.content.clone()]),
        (&bug, vec![issue.content.clone()]),
        (&docs, vec![]),
    ] {
        let key = super::repository_issues::filter_key(filter);
        let revision = cache.begin_repository_data(&account, repo, &key).unwrap();
        cache
            .finish_repository_data(
                &account,
                repo,
                &key,
                revision,
                &RepositoryIssues {
                    issues,
                    columns: vec![],
                    next_cursor: None,
                    complete: true,
                    fetched_at: "2000-01-01T00:00:00Z".into(),
                },
            )
            .unwrap();
    }

    let count = |cache: &Cache, filter| {
        cache
            .repository_issues(&account, repo, filter)
            .unwrap()
            .unwrap()
            .issues
            .len()
    };
    assert_eq!(count(&cache, &bug), 1);
    assert_eq!(count(&cache, &docs), 0);
    let seq = cache
        .enqueue_issue(
            &account,
            &IssueIntent::EditLabels {
                content_id: content.clone(),
                add: vec![new.clone()],
                remove: vec!["L_old".into()],
            },
        )
        .unwrap();

    assert_eq!(count(&cache, &bug), 0);
    assert_eq!(count(&cache, &docs), 1);
    cache
        .finish_label_edit(seq, &account, &content, &[new])
        .unwrap();
    assert_eq!(count(&cache, &bug), 0);
    assert_eq!(count(&cache, &docs), 1);
}
