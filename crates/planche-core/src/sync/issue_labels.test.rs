use super::*;
use crate::cache::Cache;
use crate::description::{Descriptions, HOST};
use crate::domain::{ItemContent, ItemId, ProjectId, ProjectMeta, RateUsage};
use crate::github::ops::ItemsPage;
use crate::issue::IssueIntent;
use crate::issue::labels::{IssueLabelCatalog, IssueLabelChange};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
struct LabelRemote {
    actual: Mutex<Vec<Label>>,
    writes: Mutex<Vec<(bool, Vec<String>)>>,
    offline_remove: AtomicBool,
    deleted_label: AtomicBool,
    inaccessible: AtomicBool,
}

impl Remote for LabelRemote {
    async fn board_page(&self, _: &str, _: u32) -> Result<(ProjectMeta, ItemsPage)> {
        unreachable!("standalone edits do not query Projects")
    }

    async fn items_page(&self, _: &ProjectId, _: &str) -> Result<ItemsPage> {
        unreachable!("standalone edits do not query Projects")
    }

    async fn issue_labels(&self, _: &UserId, _: &ContentId) -> Result<Option<(bool, Vec<Label>)>> {
        if self.inaccessible.load(Ordering::SeqCst) {
            return Ok(None);
        }
        Ok(Some((true, self.actual.lock().unwrap().clone())))
    }

    async fn execute(&self, operation: &Operation) -> Result<Option<ItemId>> {
        let Operation::ChangeIssueLabels { add, labels, .. } = operation else {
            unreachable!("label edits do not write Project fields");
        };
        self.writes.lock().unwrap().push((*add, labels.clone()));

        if !*add && self.offline_remove.swap(false, Ordering::SeqCst) {
            return Err(Error::Network("offline before removal".into()));
        }
        if *add && self.deleted_label.load(Ordering::SeqCst) {
            return Err(Error::Http(404));
        }

        let mut actual = self.actual.lock().unwrap();
        if *add {
            actual.extend(labels.iter().map(|id| label(id)));
        } else {
            actual.retain(|entry| entry.id.as_ref().is_none_or(|id| !labels.contains(id)));
        }

        Ok(None)
    }

    fn usage(&self) -> RateUsage {
        RateUsage::default()
    }
}

fn label(id: &str) -> Label {
    Label {
        id: Some(id.into()),
        name: id.into(),
        color: "c5def5".into(),
    }
}

async fn prepare(cache: &Mutex<Cache>) -> (Descriptions, UserId, ContentId) {
    let session = Descriptions::default();
    let account = UserId("U_labels".into());
    session.unlock(account.clone());
    let mut issue = crate::fixtures::issue_record();
    let ItemContent::Issue { id, labels, .. } = &mut issue.content else {
        unreachable!("issue fixture");
    };
    let content = id.clone();
    *labels = vec![label("old"), label("unchanged")];
    issue.permissions.as_mut().unwrap().label = true;
    session
        .refresh_issue(cache, &account, &content, async {
            Ok(Some((issue, "Cached text".into())))
        })
        .await
        .unwrap();
    let result = session
        .refresh_issue_label_catalog(cache, &account, &content, async {
            Ok(Some((
                true,
                vec![label("new"), label("old"), label("unchanged")],
            )))
        })
        .await
        .unwrap();
    assert!(matches!(result, IssueLabelCatalog::Ready { .. }));
    (session, account, content)
}

fn intent(content: &ContentId) -> IssueIntent {
    IssueIntent::EditLabels {
        content_id: content.clone(),
        add: vec![label("new")],
        remove: vec!["old".into()],
    }
}

fn local_labels(cache: &Mutex<Cache>, account: &UserId, content: &ContentId) -> Vec<Label> {
    let issue = cache
        .lock()
        .unwrap()
        .issue(HOST, account, content)
        .unwrap()
        .unwrap();
    let ItemContent::Issue { labels, .. } = issue.content else {
        unreachable!()
    };
    labels
}

#[tokio::test]
async fn issue_labels_resume_only_remaining_changes_and_preserve_concurrent_edits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.sqlite");
    let cache = Mutex::new(Cache::open(&path).unwrap());
    let (session, account, content) = prepare(&cache).await;
    let remote = LabelRemote {
        actual: Mutex::new(vec![label("old"), label("unchanged")]),
        offline_remove: AtomicBool::new(true),
        ..LabelRemote::default()
    };

    session
        .enqueue_issue(&cache, &account, &intent(&content))
        .unwrap();
    assert_eq!(
        local_labels(&cache, &account, &content),
        [label("unchanged"), label("new")]
    );
    assert!(
        session
            .flush_issues(&cache, &account, &remote, |_| {})
            .await
            .unwrap_err()
            .is_transient()
    );
    assert!(
        cache
            .lock()
            .unwrap()
            .cached_issue_labels(&account, &content)
            .unwrap()
            .pending
    );
    drop(cache);
    *remote.actual.lock().unwrap() = vec![label("old"), label("unchanged"), label("concurrent")];

    let cache = Mutex::new(Cache::open(path).unwrap());
    let mut changes = Vec::new();
    session
        .flush_issues(&cache, &account, &remote, |change| changes.push(change))
        .await
        .unwrap();

    assert_eq!(
        *remote.writes.lock().unwrap(),
        [
            (true, vec!["new".to_owned()]),
            (false, vec!["old".to_owned()]),
            (false, vec!["old".to_owned()]),
        ]
    );
    assert_eq!(
        local_labels(&cache, &account, &content),
        [label("unchanged"), label("concurrent")]
    );
    assert_eq!(changes[0].labels, Some(IssueLabelChange::Updated));
    assert!(changes[0].error.is_none());
    assert!(
        !cache
            .lock()
            .unwrap()
            .cached_issue_labels(&account, &content)
            .unwrap()
            .pending
    );
}

#[tokio::test]
async fn a_deleted_label_drops_the_failed_edit_without_discarding_the_readable_issue() {
    let cache = Mutex::new(Cache::open(":memory:").unwrap());
    let (session, account, content) = prepare(&cache).await;
    let remote = LabelRemote {
        actual: Mutex::new(vec![label("old"), label("unchanged")]),
        deleted_label: AtomicBool::new(true),
        ..LabelRemote::default()
    };

    session
        .enqueue_issue(&cache, &account, &intent(&content))
        .unwrap();
    let mut changes = Vec::new();
    session
        .flush_issues(&cache, &account, &remote, |change| changes.push(change))
        .await
        .unwrap();

    assert_eq!(changes[0].labels, Some(IssueLabelChange::Updated));
    assert!(
        changes[0]
            .error
            .as_deref()
            .unwrap()
            .contains("label was removed")
    );
    assert_eq!(
        local_labels(&cache, &account, &content),
        [label("old"), label("unchanged")]
    );
    assert_eq!(remote.writes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn label_edits_hide_protected_content_and_catalog_after_access_is_lost() {
    let cache = Mutex::new(Cache::open(":memory:").unwrap());
    let (session, account, content) = prepare(&cache).await;
    let remote = LabelRemote {
        inaccessible: AtomicBool::new(true),
        ..LabelRemote::default()
    };

    session
        .enqueue_issue(&cache, &account, &intent(&content))
        .unwrap();
    let mut changes = Vec::new();
    session
        .flush_issues(&cache, &account, &remote, |change| changes.push(change))
        .await
        .unwrap();

    assert_eq!(changes[0].labels, Some(IssueLabelChange::Unavailable));
    assert!(remote.writes.lock().unwrap().is_empty());
    let cache = cache.lock().unwrap();
    assert!(cache.issue(HOST, &account, &content).unwrap().is_none());
    assert!(
        cache
            .issue_description(HOST, &account, &content)
            .unwrap()
            .is_none()
    );
    let status = cache.cached_issue_labels(&account, &content).unwrap();
    assert!(status.catalog.is_none() && !status.pending);
}
