use super::*;
use crate::github::fixtures::FakeGithub;
use crate::issue::publication::PublishedIssue;

fn creation() -> Publication {
    Publication::Create {
        repository: "HorebZ/Planche".into(),
        title: "A real issue".into(),
        body: "Keep this **Markdown**.".into(),
        parent_id: None,
    }
}

#[test]
fn double_submission_and_restart_never_resend_an_unconfirmed_creation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.sqlite");
    let mut cache = Cache::open(&path).unwrap();
    let account = UserId("account".into());
    let other = UserId("other".into());
    let context = ContentId("create:repository".into());

    let seq = cache
        .enqueue_publication(&account, &context, &creation())
        .unwrap();
    assert_eq!(
        cache
            .enqueue_publication(&account, &context, &creation())
            .unwrap(),
        seq
    );
    assert_eq!(cache.claim_issue(&account).unwrap().unwrap().seq, seq);
    assert!(cache.claim_issue(&account).unwrap().is_none());
    drop(cache);

    let mut cache = Cache::open(&path).unwrap();
    cache.reset_issue_in_flight(&account).unwrap();

    let receipt = cache.publication(&account, &context).unwrap().unwrap();
    assert_eq!(receipt.action, creation());
    assert!(matches!(
        receipt.outcome,
        Some(PublicationOutcome::Uncertain { .. })
    ));
    assert!(cache.publication(&other, &context).unwrap().is_none());
    assert_eq!(
        cache
            .enqueue_publication(&account, &context, &creation())
            .unwrap(),
        seq
    );
    assert!(cache.claim_issue(&account).unwrap().is_none());
}

#[tokio::test]
async fn retrying_project_addition_retains_the_confirmed_issue() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = Cache::open(dir.path().join("cache.sqlite")).unwrap();
    let account = UserId("U_viewer".into());
    let context = ContentId("create:project".into());
    let project = crate::sync::full_sync(&mut cache, &FakeGithub::new(), "@me", 2, |_, _, _| {})
        .await
        .unwrap()
        .project;
    let issue = PublishedIssue {
        id: ContentId("I_1".into()),
        url: "https://github.com/HorebZ/Planche/issues/60".into(),
    };

    let seq = cache
        .enqueue_publication(&account, &context, &creation())
        .unwrap();
    cache.claim_issue(&account).unwrap().unwrap();
    cache
        .finish_publication(
            seq,
            &PublicationOutcome::Published {
                issue: issue.clone(),
                added: false,
            },
        )
        .unwrap();

    cache.add_publication(&account, &context, &project).unwrap();
    let adding = cache.claim_issue(&account).unwrap().unwrap();
    assert_eq!(adding.seq, seq);
    assert_eq!(
        adding.intent.to_operations(),
        [crate::intent::Operation::PublishIssue {
            action: Publication::AddToProject {
                project_id: project.clone(),
                issue: issue.clone()
            },
        }]
    );
    cache.reset_issue_in_flight(&account).unwrap();
    assert!(matches!(
        cache.publication(&account, &context).unwrap().unwrap().outcome,
        Some(PublicationOutcome::AddFailed { issue: confirmed, .. }) if confirmed == issue
    ));

    cache.add_publication(&account, &context, &project).unwrap();
    assert_eq!(cache.claim_issue(&account).unwrap().unwrap(), adding);
    cache
        .finish_publication(seq, &PublicationOutcome::Published { issue, added: true })
        .unwrap();

    assert!(cache.claim_issue(&account).unwrap().is_none());
    assert!(cache.add_publication(&account, &context, &project).is_err());
}

#[tokio::test]
async fn an_unconfirmed_conversion_leaves_the_project_draft_and_its_fields_intact() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = Cache::open(dir.path().join("cache.sqlite")).unwrap();
    let account = UserId("U_viewer".into());
    let context = ContentId("convert:draft".into());
    let github = FakeGithub::new();
    github.edit(|state| {
        let project_id = state.meta.id.clone();
        let single_selects = state.items[0].single_selects.clone();
        FakeGithub::server_apply(
            state,
            &crate::intent::Operation::AddDraftIssue {
                project_id,
                title: "Draft to convert".into(),
            },
        );
        state.items.last_mut().unwrap().single_selects = single_selects;
    });
    let project = crate::sync::full_sync(&mut cache, &github, "@me", 2, |_, _, _| {})
        .await
        .unwrap()
        .project;
    cache.activate_account(&account).unwrap();
    let (_, before) = cache.snapshot(&project).unwrap().unwrap();
    let item = before
        .iter()
        .find(|item| !item.archived && matches!(item.content, ItemContent::Draft { .. }))
        .unwrap();

    cache
        .enqueue_publication(
            &account,
            &context,
            &Publication::Convert {
                repository: "HorebZ/Planche".into(),
                project_id: project.clone(),
                item_id: item.id.clone(),
            },
        )
        .unwrap();
    assert!(
        cache
            .enqueue(&Intent::UpdateDraft {
                project_id: project.clone(),
                item_id: item.id.clone(),
                title: "Concurrent edit".into(),
                body: "Text".into(),
            })
            .is_err()
    );

    let session = crate::description::Descriptions::default();
    session.unlock(account.clone());
    let cache = std::sync::Mutex::new(cache);
    let mut changes = Vec::new();
    session
        .flush_issues(&cache, &account, &github, |change| changes.push(change))
        .await
        .unwrap();

    let cache = cache.into_inner().unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(cache.snapshot(&project).unwrap().unwrap().1, before);
    assert!(matches!(
        cache
            .publication(&account, &context)
            .unwrap()
            .unwrap()
            .outcome,
        Some(PublicationOutcome::Uncertain { .. })
    ));
}
