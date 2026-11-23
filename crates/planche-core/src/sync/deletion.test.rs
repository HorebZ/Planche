use super::*;
use crate::cache::Cache;
use crate::description::{Descriptions, HOST};
use crate::domain::{ItemContent, ItemId, ProjectId, ProjectMeta, RateUsage};
use crate::fixtures::issue_record;
use crate::github::ops::ItemsPage;
use crate::intent::Operation;
use crate::issue::IssueIntent;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
struct RemoteDeletion {
    permission_refused: bool,
    force_reply_loss: bool,
    sends: AtomicUsize,
    probes: AtomicUsize,
}

impl Remote for RemoteDeletion {
    async fn board_page(&self, _: &str, _: u32) -> Result<(ProjectMeta, ItemsPage)> {
        unreachable!("issue deletion does not fetch Projects")
    }

    async fn items_page(&self, _: &ProjectId, _: &str) -> Result<ItemsPage> {
        unreachable!("issue deletion does not fetch Projects")
    }

    async fn execute(&self, _: &Operation) -> Result<Option<ItemId>> {
        unreachable!("issue deletion uses its own confirmation")
    }

    fn usage(&self) -> RateUsage {
        RateUsage::default()
    }

    async fn issue_deletion_target(
        &self,
        _: &UserId,
        _: &ContentId,
        _: &IssueDeletionConfirmation,
    ) -> Result<IssueDeletionProbe> {
        Ok(IssueDeletionProbe {
            repository_id: "R_1".into(),
            repository_permission: Some("ADMIN".into()),
        })
    }

    async fn delete_issue(&self, _: &ContentId, _: &IssueDeletionProbe) -> Result<()> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        if self.permission_refused {
            return Err(Error::Http(403));
        }
        if self.force_reply_loss {
            return Err(Error::Network("delete response lost".into()));
        }

        Ok(())
    }

    async fn verify_issue_deletion(
        &self,
        _: &UserId,
        _: &ContentId,
        _: u32,
        _: &IssueDeletionProbe,
    ) -> Result<bool> {
        if self.probes.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(Error::Network("first read unavailable".into()));
        }

        Ok(true)
    }
}

async fn prepared(
    cache: Cache,
    permitted: bool,
) -> (Mutex<Cache>, Descriptions, UserId, IssueIntent) {
    let cache = Mutex::new(cache);
    let session = Descriptions::default();
    let account = UserId("U_1".into());
    session.unlock(account.clone());
    let mut issue = issue_record();
    issue.permissions.as_mut().unwrap().delete = permitted;
    let ItemContent::Issue {
        id,
        repo,
        number,
        title,
        ..
    } = &issue.content
    else {
        unreachable!()
    };
    let intent = IssueIntent::DeleteIssue {
        content_id: id.clone(),
        confirmation: IssueDeletionConfirmation {
            repository: repo.clone(),
            number: *number,
            title: title.clone(),
        },
        probe: None,
    };
    session
        .refresh_issue(&cache, &account, intent.content_id(), async {
            Ok(Some((issue, "Original".into())))
        })
        .await
        .unwrap();

    (cache, session, account, intent)
}

#[tokio::test]
async fn issue_deletion_resumes_with_verification_only_after_a_lost_response() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.sqlite");
    let (cache, session, account, intent) = prepared(Cache::open(&path).unwrap(), true).await;
    let remote = RemoteDeletion {
        force_reply_loss: true,
        ..RemoteDeletion::default()
    };
    let content = intent.content_id().clone();
    session.enqueue_issue(&cache, &account, &intent).unwrap();

    assert!(matches!(
        session
            .flush_issues(&cache, &account, &remote, |_| {})
            .await,
        Err(Error::Network(_))
    ));
    assert!(
        cache
            .lock()
            .unwrap()
            .issue_deletion_pending(&account, &content)
            .unwrap()
    );
    assert_eq!(remote.sends.load(Ordering::SeqCst), 1);
    drop(cache);

    let cache = Mutex::new(Cache::open(&path).unwrap());
    cache
        .lock()
        .unwrap()
        .reset_issue_in_flight(&account)
        .unwrap();
    let mut events = Vec::new();
    session
        .flush_issues(&cache, &account, &remote, |change| events.push(change))
        .await
        .unwrap();

    assert_eq!(remote.sends.load(Ordering::SeqCst), 1);
    assert_eq!(remote.probes.load(Ordering::SeqCst), 2);
    assert!(events[0].deleted.is_some());
    assert!(
        cache
            .lock()
            .unwrap()
            .issue(HOST, &account, &content)
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn issue_deletion_requires_repository_permission_and_refusal_keeps_the_issue() {
    let (cache, session, account, intent) = prepared(Cache::open(":memory:").unwrap(), false).await;
    assert!(matches!(
        session.enqueue_issue(&cache, &account, &intent),
        Err(Error::Http(403))
    ));

    let (cache, session, account, intent) = prepared(Cache::open(":memory:").unwrap(), true).await;
    let remote = RemoteDeletion {
        permission_refused: true,
        ..RemoteDeletion::default()
    };
    session.enqueue_issue(&cache, &account, &intent).unwrap();
    let mut events = Vec::new();
    session
        .flush_issues(&cache, &account, &remote, |change| events.push(change))
        .await
        .unwrap();

    assert_eq!(remote.probes.load(Ordering::SeqCst), 0);
    assert!(events[0].deleted.is_none());
    assert!(events[0].error.is_some());
    assert!(
        cache
            .lock()
            .unwrap()
            .issue(HOST, &account, intent.content_id())
            .unwrap()
            .is_some()
    );
}
