use super::*;
use crate::domain::{
    ContentId, FieldId, IssueState, ItemContent, ItemId, OptionId, ProjectId, ProjectMeta,
    RateUsage,
};
use crate::github::fixtures::FakeGithub;
use crate::github::ops::ItemsPage;
use crate::intent::{Operation, Placement};
use crate::issue::state::{IssueStateTarget, IssueStatusMapping};
use crate::sync::{Sent, flush, full_sync};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

struct IssueStateRemote {
    github: FakeGithub,
    state: Mutex<ObservedIssueState>,
    lose_status_reply: AtomicBool,
    lose_issue_reply: AtomicBool,
    lose_verification_read: AtomicBool,
    external_reason: Option<&'static str>,
    issue_sends: AtomicUsize,
}

impl IssueStateRemote {
    fn new(external_reason: Option<&'static str>) -> Self {
        Self {
            github: FakeGithub::new(),
            state: Mutex::new(ObservedIssueState {
                state: IssueState::Open,
                reason: None,
                can_close: true,
                can_reopen: true,
                can_update: true,
            }),
            lose_status_reply: AtomicBool::default(),
            lose_issue_reply: AtomicBool::default(),
            lose_verification_read: AtomicBool::default(),
            external_reason,
            issue_sends: AtomicUsize::default(),
        }
    }
}

impl Remote for IssueStateRemote {
    async fn board_page(&self, owner: &str, number: u32) -> Result<(ProjectMeta, ItemsPage)> {
        self.github.board_page(owner, number).await
    }

    async fn items_page(&self, project: &ProjectId, cursor: &str) -> Result<ItemsPage> {
        self.github.items_page(project, cursor).await
    }

    async fn execute(&self, operation: &Operation) -> Result<Option<ItemId>> {
        let result = self.github.execute(operation).await?;
        if matches!(operation, Operation::SetSingleSelect { .. }) {
            if let Some(reason) = self.external_reason {
                let mut current = self.state.lock().unwrap();
                current.state = IssueState::Closed;
                current.reason = Some(reason.into());
            }
            if self.lose_status_reply.swap(false, Ordering::SeqCst) {
                return Err(Error::Network("Project write response lost".into()));
            }
        }
        Ok(result)
    }

    async fn mapped_project_status(
        &self,
        _: &ProjectId,
        item: &ItemId,
        field: &FieldId,
    ) -> Result<Option<OptionId>> {
        Ok(self.github.edit(|state| {
            state
                .items
                .iter()
                .find(|card| &card.id == item)
                .and_then(|card| card.option_for(field))
                .cloned()
        }))
    }

    async fn issue_state(&self, _: &UserId, _: &ContentId) -> Result<ObservedIssueState> {
        if self.lose_verification_read.swap(false, Ordering::SeqCst) {
            return Err(Error::Network("verification read unavailable".into()));
        }
        Ok(self.state.lock().unwrap().clone())
    }

    async fn set_issue_state(
        &self,
        _: &ContentId,
        target: IssueStateTarget,
        _: &ObservedIssueState,
    ) -> Result<()> {
        self.issue_sends.fetch_add(1, Ordering::SeqCst);
        let mut current = self.state.lock().unwrap();
        current.state = target.state();
        current.reason = target.reason().map(str::to_owned);

        if self.lose_issue_reply.swap(false, Ordering::SeqCst) {
            self.lose_verification_read.store(true, Ordering::SeqCst);
            return Err(Error::Network("issue write response lost".into()));
        }
        Ok(())
    }

    fn usage(&self) -> RateUsage {
        self.github.usage()
    }
}

async fn prepare(
    cache: &mut Cache,
    remote: &IssueStateRemote,
) -> (UserId, ProjectId, IssueStatusMapping, Intent, ContentId) {
    let account = UserId("U_viewer".into());
    cache.activate_account(&account).unwrap();
    let project = full_sync(cache, remote, "@me", 2, |_, _, _| {})
        .await
        .unwrap()
        .project;

    let board = cache.board(&project, None).unwrap().unwrap();
    let (source, card, content) = board
        .columns
        .iter()
        .find_map(|source| {
            source.cards.iter().find_map(|card| match &card.content {
                ItemContent::Issue {
                    id,
                    state: IssueState::Open,
                    ..
                } => Some((source, card, id.clone())),
                _ => None,
            })
        })
        .unwrap();
    let target = board
        .columns
        .iter()
        .find(|column| column.option_id.is_some() && column.option_id != source.option_id)
        .unwrap();
    let mapping = IssueStatusMapping {
        field_id: board.field.id.clone(),
        option_id: target.option_id.clone().unwrap(),
        target: IssueStateTarget::NotPlanned,
    };
    let intent = Intent::move_card(&board, &card.item_id, Some(target), Placement::Keep);
    (account, project, mapping, intent, content)
}

#[tokio::test]
async fn mapped_move_recovers_both_lost_replies_with_one_write_each_and_updates_other_projects() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.sqlite");
    let mut cache = Cache::open(&path).unwrap();
    let remote = IssueStateRemote::new(None);
    let (account, project, mapping, intent, content) = prepare(&mut cache, &remote).await;
    let (mut other, mut items) = cache.snapshot(&project).unwrap().unwrap();
    other.id = ProjectId("P_other".into());
    other.number += 1;
    items.retain(|item| item.id == *intent.item_id());
    items[0].id = ItemId("PVTI_other".into());
    other.views.clear();
    for field in &mut other.fields {
        field.id.0.push_str("_other");
    }
    for (field, _) in &mut items[0].single_selects {
        field.0.push_str("_other");
    }
    let original_fields = items[0].single_selects.clone();
    cache.write_snapshot(&other, &items, false).unwrap();
    let field = mapping.field_id.clone();
    cache
        .issue_status_mappings(&account, &project, Some(vec![mapping]))
        .unwrap();

    remote.lose_status_reply.store(true, Ordering::SeqCst);
    remote.lose_issue_reply.store(true, Ordering::SeqCst);
    cache.enqueue(&intent).unwrap();
    assert!(cache.issue_state_pending(&account, &content).unwrap());
    assert!(
        flush(&mut cache, &remote, &project, |_| {})
            .await
            .unwrap_err()
            .is_transient()
    );

    drop(cache);
    let mut cache = Cache::open(path).unwrap();
    assert!(
        flush(&mut cache, &remote, &project, |_| {})
            .await
            .unwrap_err()
            .is_transient()
    );

    drop(cache);
    let mut cache = Cache::open(dir.path().join("cache.sqlite")).unwrap();
    let mut outcomes = Vec::new();
    flush(&mut cache, &remote, &project, |sent| outcomes.push(sent))
        .await
        .unwrap();

    assert!(matches!(outcomes.as_slice(), [Sent::Ok(_)]));
    assert_eq!(remote.github.edit(|state| state.executed.len()), 1);
    assert_eq!(remote.issue_sends.load(Ordering::SeqCst), 1);
    assert!(!cache.issue_state_pending(&account, &content).unwrap());
    let (_, other_items) = cache.snapshot(&other.id).unwrap().unwrap();
    assert!(matches!(
        other_items[0].content,
        ItemContent::Issue {
            state: IssueState::Closed,
            ..
        }
    ));
    assert_eq!(other_items[0].single_selects, original_fields);

    remote.github.edit(|state| {
        let item = state
            .items
            .iter_mut()
            .find(|item| &item.id == intent.item_id())
            .unwrap();
        item.single_selects.retain(|(id, _)| id != &field);
    });
    full_sync(&mut cache, &remote, "@me", 2, |_, _, _| {})
        .await
        .unwrap();
    assert!(cache.intents(&project).unwrap().is_empty());
}

#[tokio::test]
async fn mapped_move_leaves_a_workflows_conflicting_reason_and_does_not_retry_the_project_write() {
    let mut cache = Cache::open(":memory:").unwrap();
    let remote = IssueStateRemote::new(Some("COMPLETED"));
    let (account, project, mapping, intent, _) = prepare(&mut cache, &remote).await;
    cache
        .issue_status_mappings(&account, &project, Some(vec![mapping]))
        .unwrap();
    cache.enqueue(&intent).unwrap();

    let mut outcomes = Vec::new();
    flush(&mut cache, &remote, &project, |sent| outcomes.push(sent))
        .await
        .unwrap();

    assert!(matches!(
        outcomes.as_slice(),
        [Sent::Failed(_, Error::MappedMove(_))]
    ));
    assert_eq!(remote.issue_sends.load(Ordering::SeqCst), 0);
    assert_eq!(remote.github.edit(|state| state.executed.len()), 1);
    assert_eq!(
        remote.state.lock().unwrap().reason.as_deref(),
        Some("COMPLETED")
    );
}

#[tokio::test]
async fn mapping_survives_rename_is_pruned_on_delete_and_unmapped_moves_only_write_the_project() {
    let mut cache = Cache::open(":memory:").unwrap();
    let remote = IssueStateRemote::new(None);
    let (account, project, mapping, intent, _) = prepare(&mut cache, &remote).await;

    cache.enqueue(&intent).unwrap();
    flush(&mut cache, &remote, &project, |_| {}).await.unwrap();
    assert_eq!(remote.issue_sends.load(Ordering::SeqCst), 0);

    cache
        .issue_status_mappings(&account, &project, Some(vec![mapping.clone()]))
        .unwrap();
    let (mut meta, items) = cache.snapshot(&project).unwrap().unwrap();
    let field = meta
        .fields
        .iter_mut()
        .find(|field| field.id == mapping.field_id)
        .unwrap();
    field.name = "Renamed field".into();
    let options = field.options.as_mut().unwrap();
    options
        .iter_mut()
        .find(|option| option.id == mapping.option_id)
        .unwrap()
        .name = "Renamed option".into();
    let renamed = meta.clone();
    cache.write_snapshot(&renamed, &items, true).unwrap();
    assert_eq!(
        cache
            .issue_status_mappings(&account, &project, None)
            .unwrap(),
        [mapping.clone()]
    );

    meta.fields
        .iter_mut()
        .find(|field| field.id == mapping.field_id)
        .unwrap()
        .options
        .as_mut()
        .unwrap()
        .retain(|option| option.id != mapping.option_id);
    cache.write_snapshot(&meta, &items, true).unwrap();
    cache.write_snapshot(&renamed, &items, true).unwrap();
    assert!(
        cache
            .issue_status_mappings(&account, &project, None)
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn direct_issue_state_change_uses_issue_permissions_and_never_writes_project_fields() {
    use crate::description::{Descriptions, HOST};
    use crate::issue::IssueIntent;

    let remote = IssueStateRemote::new(None);
    let cache = Mutex::new(Cache::open(":memory:").unwrap());
    let account = UserId("U_viewer".into());
    let session = Descriptions::default();
    session.unlock(account.clone());
    let mut record = crate::fixtures::issue_record();
    record.permissions.as_mut().unwrap().close = false;
    let ItemContent::Issue { id, .. } = &record.content else {
        unreachable!()
    };
    let content = id.clone();
    let save = |issue| {
        session.refresh_issue(&cache, &account, &content, async {
            Ok(Some((issue, String::new())))
        })
    };
    save(record.clone()).await.unwrap();

    let close = IssueIntent::SetState {
        content_id: content.clone(),
        target: IssueStateTarget::Completed,
    };
    assert!(matches!(
        session.enqueue_issue(&cache, &account, &close),
        Err(Error::Http(403))
    ));
    record.permissions.as_mut().unwrap().close = true;
    save(record).await.unwrap();
    session.enqueue_issue(&cache, &account, &close).unwrap();

    let mut changes = Vec::new();
    session
        .flush_issues(&cache, &account, &remote, |change| changes.push(change))
        .await
        .unwrap();
    let issue = cache
        .lock()
        .unwrap()
        .issue(HOST, &account, &content)
        .unwrap()
        .unwrap();
    assert!(matches!(
        issue.content,
        ItemContent::Issue {
            state: IssueState::Closed,
            ..
        }
    ));
    assert!(changes[0].state_changed && changes[0].error.is_none());

    let reopen = IssueIntent::SetState {
        content_id: content.clone(),
        target: IssueStateTarget::Open,
    };
    session.enqueue_issue(&cache, &account, &reopen).unwrap();
    session
        .flush_issues(&cache, &account, &remote, |_| {})
        .await
        .unwrap();

    assert_eq!(remote.state.lock().unwrap().state, IssueState::Open);
    assert_eq!(remote.issue_sends.load(Ordering::SeqCst), 2);
    assert!(remote.github.edit(|state| state.executed.is_empty()));
}
