//! The cache and the sync engine, on a temporary database and a fake GitHub built from the
//! fixtures. The fake serves the 12 fixture items in pages of 6, so a full sync takes 2 pages.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::Error;
use crate::board::project_board;
use crate::cache::Cache;
use crate::domain::{Board, ItemContent, ItemId, ProjectId};
use crate::error::Result;
use crate::fixtures::FakeClock;
use crate::github::fixtures::{FakeGithub, FakeOffline};
use crate::intent::{self, Intent, Operation, Placement, to_operations};
use crate::sync::{self, Sent, SyncCommand, SyncConfig, SyncEvent, SyncInterval, SystemClock};
use tokio::sync::broadcast;

fn temp_cache(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("planche-sync-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    std::fs::create_dir_all(&dir).unwrap();

    dir.join("cache.sqlite")
}

async fn sync_once(cache: &mut Cache, github: &FakeGithub) -> Result<ProjectId> {
    sync::full_sync(cache, github, "@me", 2, |_, _, _| {})
        .await
        .map(|report| report.project)
}

async fn synced(name: &str, github: &FakeGithub) -> (PathBuf, Cache, ProjectId) {
    let path = temp_cache(name);
    let mut cache = Cache::open(&path).unwrap();
    let project = sync_once(&mut cache, github).await.unwrap();

    (path, cache, project)
}

fn server_board(cache: &Cache, project: &ProjectId) -> Board {
    let (meta, items) = cache.snapshot(project).unwrap().unwrap();

    project_board(&meta, None, &items).unwrap()
}

/// Column names and card IDs in order, without the cache's flags and timestamps.
fn layout(board: &Board) -> Vec<(String, Vec<ItemId>)> {
    board
        .columns
        .iter()
        .map(|c| {
            (
                c.name.clone(),
                c.cards.iter().map(|card| card.item_id.clone()).collect(),
            )
        })
        .collect()
}

fn column_of(board: &Board, item: &ItemId) -> String {
    board
        .columns
        .iter()
        .find(|c| c.cards.iter().any(|card| &card.item_id == item))
        .map(|c| c.name.clone())
        .unwrap()
}

/// Moves the first card of the Todo column to `column`.
fn move_todo_card(board: &Board, column: &str) -> Intent {
    let todo = board.columns.iter().find(|c| c.name == "Todo").unwrap();
    let target = intent::find_column(board, column).unwrap();

    Intent::move_card(board, &todo.cards[0].item_id, target, Placement::Keep)
}

#[tokio::test]
async fn a_failure_on_page_2_leaves_the_cache_byte_for_byte() {
    let github = FakeGithub::new();
    let (path, mut cache, _) = synced("page-2", &github).await;
    let files = |path: &Path| {
        ["", "-wal"].map(|suffix| std::fs::read(format!("{}{suffix}", path.display())).unwrap())
    };
    let before = files(&path);

    github.edit(|s| {
        s.items.remove(0);
        s.fail_page = Some(2);
    });

    assert!(sync_once(&mut cache, &github).await.is_err());
    assert_eq!(files(&path), before);
}

#[tokio::test]
async fn a_project_removed_during_sync_stays_removed_until_a_new_fetch_succeeds() {
    let github = FakeGithub::new();
    let (path, mut cache, project) = synced("lost-project-access", &github).await;
    let mut listing_cache = Cache::open(&path).unwrap();
    let empty_list = crate::domain::ProjectList {
        owners: Vec::new(),
        sso_blocked: Vec::new(),
    };

    let result = sync::full_sync(&mut cache, &github, "@me", 2, |page, _, _| {
        if page == 1 {
            listing_cache.reconcile_projects(&empty_list).unwrap();
        }
    })
    .await;

    assert!(matches!(result, Err(Error::ProjectNotFound { .. })));
    assert!(cache.snapshot(&project).unwrap().is_none());
    drop(cache);
    let mut cache = Cache::open(path).unwrap();

    assert!(cache.projects().unwrap().owners.is_empty());
    assert!(
        sync::full_sync(&mut cache, &FakeOffline, "@me", 2, |_, _, _| {})
            .await
            .is_err()
    );
    assert!(cache.projects().unwrap().owners.is_empty());

    sync_once(&mut cache, &github).await.unwrap();

    assert!(cache.snapshot(&project).unwrap().is_some());
    assert_eq!(cache.projects().unwrap().owners[0].projects[0].id, project);
}

#[tokio::test]
async fn an_item_deleted_on_the_server_leaves_the_cache() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("deleted", &github).await;
    let gone = github.edit(|s| s.items.remove(7).id);

    sync_once(&mut cache, &github).await.unwrap();

    let (_, items) = cache.snapshot(&project).unwrap().unwrap();

    assert_eq!(items.len(), 11);
    assert!(items.iter().all(|i| i.id != gone));
}

#[tokio::test]
async fn the_cache_reads_back_what_the_sync_wrote() {
    let github = FakeGithub::new();
    let (_, cache, project) = synced("round-trip", &github).await;
    let (meta, items) = cache.snapshot(&project).unwrap().unwrap();

    github.edit(|s| {
        assert_eq!(items, s.items);
        assert_eq!(meta, s.meta);
    });

    assert_eq!(cache.project_id("@me", 2).unwrap(), Some(project.clone()));
    assert_eq!(cache.project_id("horebz", 2).unwrap(), Some(project));
}

#[tokio::test]
async fn a_pending_move_on_the_old_snapshot_shows_the_new_column() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("pending", &github).await;
    let intent = move_todo_card(&server_board(&cache, &project), "Done");

    cache.enqueue(&intent).unwrap();

    let shown = cache.board(&project, None).unwrap().unwrap();

    assert_eq!(column_of(&shown, intent.item_id()), "Done");
    assert_eq!(cache.pending_count(&project).unwrap(), 1);
}

#[tokio::test]
async fn the_same_move_on_an_up_to_date_snapshot_gives_the_same_board() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("up-to-date", &github).await;
    let board = server_board(&cache, &project);
    let intent = move_todo_card(&board, "Done");

    cache.enqueue(&intent).unwrap();
    // Another client made the same move, and the next sync sees it.
    github.edit(|s| {
        for operation in to_operations(&intent, &board).unwrap() {
            FakeGithub::server_apply(s, &operation);
        }
    });
    sync_once(&mut cache, &github).await.unwrap();

    let server = server_board(&cache, &project);

    assert_eq!(column_of(&server, intent.item_id()), "Done");
    assert_eq!(
        layout(&cache.board(&project, None).unwrap().unwrap()),
        layout(&server)
    );
}

#[tokio::test]
async fn a_failed_mutation_disappears_and_the_board_returns_to_the_server_state() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("failed", &github).await;
    let server = server_board(&cache, &project);

    cache.enqueue(&move_todo_card(&server, "Done")).unwrap();
    github.edit(|s| s.fail_mutations = true);

    let mut outcomes = Vec::new();

    sync::flush(&mut cache, &github, &project, |sent| outcomes.push(sent))
        .await
        .unwrap();

    assert!(matches!(outcomes.as_slice(), [Sent::Failed(..)]));
    assert_eq!(cache.pending_count(&project).unwrap(), 0);
    assert_eq!(
        layout(&cache.board(&project, None).unwrap().unwrap()),
        layout(&server)
    );
}

#[tokio::test]
async fn a_transient_failure_keeps_the_row_pending() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("transient", &github).await;
    let intent = move_todo_card(&server_board(&cache, &project), "Done");

    cache.enqueue(&intent).unwrap();

    let offline = FakeOffline;
    let error = sync::flush(&mut cache, &offline, &project, |_| {}).await;

    assert!(matches!(error, Err(Error::Network(_))));
    assert_eq!(cache.pending_count(&project).unwrap(), 1);

    let shown = cache.board(&project, None).unwrap().unwrap();

    assert_eq!(column_of(&shown, intent.item_id()), "Done");
}

#[tokio::test]
async fn two_pending_moves_of_one_card_merge_and_only_the_last_is_sent() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("merge", &github).await;
    let board = server_board(&cache, &project);
    let first = move_todo_card(&board, "Done");

    let Intent::MoveCard { item_id, .. } = &first else {
        unreachable!()
    };

    cache
        .enqueue(&Intent::move_card(&board, item_id, None, Placement::Top))
        .unwrap();
    cache.enqueue(&first).unwrap();

    let Intent::MoveCard {
        to,
        placement: kept,
        ..
    } = &cache.intents(&project).unwrap()[0]
    else {
        unreachable!()
    };

    assert_eq!(cache.intents(&project).unwrap().len(), 1);
    // The last move's `Keep` inherits the replaced move's `Top`.
    assert_eq!(*kept, Placement::Top);

    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();

    let executed = github.edit(|s| s.executed.clone());

    assert_eq!(executed.len(), 2);
    assert!(matches!(
        &executed[0],
        Operation::SetSingleSelect { option_id, .. } if Some(option_id) == to.as_ref()
    ));
}

#[tokio::test]
async fn an_acked_move_is_replayed_until_the_snapshot_shows_it_or_for_two_syncs() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("acked", &github).await;
    let intent = move_todo_card(&server_board(&cache, &project), "Done");
    let shows_done = |cache: &Cache| {
        column_of(
            &cache.board(&project, None).unwrap().unwrap(),
            intent.item_id(),
        ) == "Done"
    };

    // GitHub accepts the mutation but keeps serving the old state.
    github.edit(|s| s.apply_mutations = false);
    cache.enqueue(&intent).unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();

    assert_eq!(cache.pending_count(&project).unwrap(), 0);

    sync_once(&mut cache, &github).await.unwrap();

    assert!(shows_done(&cache), "replayed after the first stale sync");

    sync_once(&mut cache, &github).await.unwrap();

    assert!(!shows_done(&cache), "dropped after the second sync");

    // When the snapshot reflects the move, the first sync retires the row.
    github.edit(|s| s.apply_mutations = true);
    cache.enqueue(&intent).unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();

    assert!(cache.intents(&project).unwrap().is_empty());
    assert!(shows_done(&cache));
}

#[tokio::test]
async fn an_older_acked_move_does_not_outlive_a_newer_one_the_snapshot_shows() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("superseded", &github).await;
    let board = server_board(&cache, &project);
    let there = move_todo_card(&board, "Done");
    let back = Intent::move_card(
        &board,
        there.item_id(),
        intent::find_column(&board, "Todo").unwrap(),
        Placement::Keep,
    );

    for intent in [&there, &back] {
        cache.enqueue(intent).unwrap();
        sync::flush(&mut cache, &github, &project, |_| {})
            .await
            .unwrap();
    }

    sync_once(&mut cache, &github).await.unwrap();

    assert!(cache.intents(&project).unwrap().is_empty());

    let shown = cache.board(&project, None).unwrap().unwrap();

    assert_eq!(column_of(&shown, there.item_id()), "Todo");
}

#[tokio::test]
async fn a_row_in_flight_at_startup_is_sent_again_once() {
    let github = FakeGithub::new();
    let (path, mut cache, project) = synced("in-flight", &github).await;
    let board = server_board(&cache, &project);
    let intent = move_todo_card(&board, "Done");

    cache.enqueue(&intent).unwrap();

    // The process dies between the claim and the ack.
    assert!(cache.claim_next(&project).unwrap().is_some());
    assert!(cache.claim_next(&project).unwrap().is_none());

    drop(cache);

    let engine = sync::spawn(
        Cache::open(&path).unwrap(),
        github.clone(),
        config(SyncInterval::Manual, true),
        Arc::new(SystemClock),
    );
    let mut events = engine.subscribe();

    engine.send(SyncCommand::Now).await;

    let events = until_synced(&mut events).await;

    assert!(
        events
            .iter()
            .any(|e| matches!(e, SyncEvent::MutationOk(m) if m.intent == intent))
    );
    assert_eq!(
        github.edit(|s| s.executed.clone()),
        to_operations(&intent, &board).unwrap()
    );
}

#[tokio::test]
async fn two_connections_write_at_once_without_database_is_locked() {
    let github = FakeGithub::new();
    let (path, cache, project) = synced("locked", &github).await;
    let (meta, items) = cache.snapshot(&project).unwrap().unwrap();
    let intent = move_todo_card(&server_board(&cache, &project), "Done");

    drop(cache);

    let writers: Vec<_> = (0..2)
        .map(|n| {
            let (path, meta, items, intent) =
                (path.clone(), meta.clone(), items.clone(), intent.clone());

            std::thread::spawn(move || {
                let mut cache = Cache::open(&path).unwrap();

                for _ in 0..100 {
                    if n == 0 {
                        cache.write_snapshot(&meta, &items, true).unwrap();
                    } else {
                        cache.enqueue(&intent).unwrap();
                    }
                }
            })
        })
        .collect();

    for writer in writers {
        writer.join().unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn a_wall_clock_jump_longer_than_the_interval_syncs_unless_sync_on_wake_is_off() {
    for sync_on_wake in [true, false] {
        let github = FakeGithub::new();
        let clock = Arc::new(FakeClock::new());
        let engine = sync::spawn(
            Cache::open(temp_cache(&format!("wake-{sync_on_wake}"))).unwrap(),
            github.clone(),
            config(SyncInterval::OneMinute, sync_on_wake),
            clock.clone(),
        );
        let mut events = engine.subscribe();

        engine.send(SyncCommand::Now).await;
        until_synced(&mut events).await;

        *clock.slept.lock().unwrap() = Duration::from_secs(10 * 60);

        let woke = tokio::time::timeout(Duration::from_secs(30), until_synced(&mut events)).await;

        assert_eq!(woke.is_ok(), sync_on_wake, "sync_on_wake = {sync_on_wake}");

        let fetches = if sync_on_wake { 2 } else { 1 };

        assert_eq!(github.edit(|s| s.fetches), fetches);
    }
}

#[tokio::test(start_paused = true)]
async fn focus_syncs_when_the_last_sync_is_older_than_30_s_unless_manual() {
    for (interval, after, expected) in [
        (SyncInterval::FiveMinutes, 10, 1),
        (SyncInterval::FiveMinutes, 31, 2),
        (SyncInterval::Manual, 31, 1),
    ] {
        let github = FakeGithub::new();
        let clock = Arc::new(FakeClock::new());
        let engine = sync::spawn(
            Cache::open(temp_cache(&format!("focus-{interval:?}-{after}"))).unwrap(),
            github.clone(),
            config(interval, true),
            clock.clone(),
        );
        let mut events = engine.subscribe();

        engine.send(SyncCommand::Now).await;
        until_synced(&mut events).await;

        *clock.awake.lock().unwrap() = Duration::from_secs(after);
        engine.send(SyncCommand::Focus).await;

        let synced = tokio::time::timeout(Duration::from_secs(5), until_synced(&mut events)).await;
        let case = format!("{interval:?} after {after} s");

        assert_eq!(synced.is_ok(), expected == 2, "{case}");
        assert_eq!(github.edit(|s| s.fetches), expected, "{case}");
    }
}

#[tokio::test]
async fn flush_sends_the_queue_without_a_sync() {
    let github = FakeGithub::new();
    let (path, cache, project) = synced("flush", &github).await;
    let board = server_board(&cache, &project);
    let intent = move_todo_card(&board, "Done");

    drop(cache);

    let engine = sync::spawn(
        Cache::open(&path).unwrap(),
        github.clone(),
        config(SyncInterval::Manual, true),
        Arc::new(SystemClock),
    );
    let mut events = engine.subscribe();

    Cache::open(&path).unwrap().enqueue(&intent).unwrap();
    engine.send(SyncCommand::Flush).await;

    loop {
        match events.recv().await.unwrap() {
            SyncEvent::MutationOk(m) => {
                assert_eq!(m.intent, intent);

                break;
            }
            SyncEvent::Synced { .. } => panic!("Flush must not sync"),
            _ => {}
        }
    }

    assert_eq!(github.edit(|s| s.fetches), 1, "only the first sync fetched");
    assert_eq!(
        github.edit(|s| s.executed.clone()),
        to_operations(&intent, &board).unwrap()
    );
}

fn config(interval: SyncInterval, sync_on_wake: bool) -> SyncConfig {
    SyncConfig {
        owner: "@me".into(),
        number: 2,
        interval,
        sync_on_wake,
    }
}

/// The events up to and including the next `Synced`. Fails on `SyncFailed`.
async fn until_synced(events: &mut broadcast::Receiver<SyncEvent>) -> Vec<SyncEvent> {
    let mut seen = Vec::new();

    loop {
        let event = events.recv().await.unwrap();

        if let SyncEvent::SyncFailed { error, .. } = &event {
            panic!("sync failed: {error}");
        }

        let done = matches!(event, SyncEvent::Synced { .. });

        seen.push(event);

        if done {
            return seen;
        }
    }
}

#[tokio::test]
async fn the_board_flags_pending_cards_and_cards_the_last_sync_changed() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("flags", &github).await;
    let flagged = |cache: &Cache| {
        let board = cache.board(&project, None).unwrap().unwrap();
        let cards: Vec<_> = board.columns.into_iter().flat_map(|c| c.cards).collect();
        let ids = |f: fn(&crate::domain::Card) -> bool| {
            cards
                .iter()
                .filter(|c| f(c))
                .map(|c| c.item_id.clone())
                .collect::<Vec<_>>()
        };

        (
            ids(|c| c.pending),
            ids(|c| c.updated_by_sync),
            board.pending_count,
        )
    };

    assert_eq!(
        flagged(&cache),
        (vec![], vec![], 0),
        "nothing after the first sync"
    );

    let board = server_board(&cache, &project);
    let local = move_todo_card(&board, "Done");

    cache.enqueue(&local).unwrap();

    assert_eq!(flagged(&cache), (vec![local.item_id().clone()], vec![], 1));

    // Someone else retitles another card on github.com.
    let remote = github.edit(|s| {
        let item = s
            .items
            .iter_mut()
            .find(|i| &i.id != local.item_id())
            .unwrap();

        if let crate::domain::ItemContent::Issue { title, .. } = &mut item.content {
            title.push_str(" (edited)");
        }

        item.updated_at = "2026-10-15T00:00:00Z".into();

        item.id.clone()
    });

    sync_once(&mut cache, &github).await.unwrap();

    assert_eq!(
        flagged(&cache),
        (vec![local.item_id().clone()], vec![remote], 1)
    );
}

fn create_draft(board: &Board, column: &str) -> Intent {
    Intent::CreateDraft {
        project_id: board.project.id.clone(),
        item_id: ItemId("draft:test".into()),
        field_id: board.field.id.clone(),
        column: intent::find_column(board, column)
            .unwrap()
            .and_then(|c| c.option_id.clone()),
        title: "Planche test draft".into(),
    }
}

fn drafts(board: &Board) -> Vec<(String, ItemId)> {
    board
        .columns
        .iter()
        .flat_map(|c| c.cards.iter().map(move |card| (c, card)))
        .filter(|(_, card)| matches!(card.content, ItemContent::Draft { .. }))
        .map(|(c, card)| (c.name.clone(), card.item_id.clone()))
        .collect()
}

#[tokio::test]
async fn draft_edits_survive_offline_restart_and_refusal_then_retry_without_moving_the_card() {
    let github = FakeGithub::new();
    let (path, mut cache, project) = synced("draft-edit", &github).await;
    let create = create_draft(&server_board(&cache, &project), "In Progress");
    cache.enqueue(&create).unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();
    let before = cache.board(&project, None).unwrap().unwrap();
    let item_id = drafts(&before)[0].1.clone();
    let title_edit = Intent::UpdateDraft {
        project_id: project.clone(),
        item_id: item_id.clone(),
        title: Some("Renamed draft".into()),
        body: None,
    };
    let body_edit = Intent::UpdateDraft {
        project_id: project.clone(),
        item_id: item_id.clone(),
        title: None,
        body: Some("# Description\n\nKeep **Markdown**.\n".into()),
    };

    cache.enqueue(&title_edit).unwrap();
    cache.enqueue(&body_edit).unwrap();
    assert!(
        sync::flush(&mut cache, &FakeOffline, &project, |_| {})
            .await
            .is_err()
    );
    drop(cache);
    let mut cache = Cache::open(&path).unwrap();
    let shown = cache.board(&project, None).unwrap().unwrap();
    let card = intent::find_card(&shown, item_id.as_str()).unwrap();

    assert!(card.pending);
    assert!(
        matches!(&card.content, ItemContent::Draft { title, body: Some(body), .. }
        if title == "Renamed draft" && body == "# Description\n\nKeep **Markdown**.\n")
    );
    assert_eq!(layout(&shown), layout(&before));
    assert_eq!(
        intent::find_card(&server_board(&cache, &project), item_id.as_str())
            .unwrap()
            .title(),
        "Planche test draft"
    );

    github.edit(|state| state.fail_mutations = true);
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();
    drop(cache);
    let mut cache = Cache::open(&path).unwrap();
    let shown = cache.board(&project, None).unwrap().unwrap();
    let card = intent::find_card(&shown, item_id.as_str()).unwrap();

    assert!(!card.pending);
    assert!(
        matches!(&card.content, ItemContent::Draft { title, edit_error: Some(_), .. } if title == "Renamed draft")
    );
    assert!(cache.claim_next(&project).unwrap().is_none());

    cache.enqueue(&title_edit).unwrap();
    cache.enqueue(&body_edit).unwrap();
    github.edit(|state| state.fail_mutations = false);
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();
    let shown = cache.board(&project, None).unwrap().unwrap();
    let card = intent::find_card(&shown, item_id.as_str()).unwrap();

    assert!(
        matches!(&card.content, ItemContent::Draft { body: Some(body), edit_error: None, .. } if body.contains("**Markdown**"))
    );
    assert!(!card.pending);
    assert_eq!(layout(&shown), layout(&before));
    assert!(cache.intents(&project).unwrap().is_empty());

    let mut meta = cache.meta(&project).unwrap().unwrap();
    let items = cache.snapshot(&project).unwrap().unwrap().1;
    meta.can_update = false;
    cache.write_snapshot(&meta, &items, true).unwrap();

    assert!(matches!(
        cache.enqueue(&title_edit),
        Err(Error::ReadOnlyProject)
    ));
}

#[tokio::test]
async fn draft_edits_reject_empty_titles_real_issues_and_temporary_drafts_before_enqueue() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("draft-edit-validation", &github).await;
    let board = server_board(&cache, &project);
    let create = create_draft(&board, "Todo");
    cache.enqueue(&create).unwrap();
    let issue = board
        .columns
        .iter()
        .flat_map(|column| &column.cards)
        .find(|card| matches!(card.content, ItemContent::Issue { .. }))
        .unwrap();
    let edit = |item_id, title: &str| Intent::UpdateDraft {
        project_id: project.clone(),
        item_id,
        title: Some(title.into()),
        body: None,
    };

    assert!(matches!(
        cache.enqueue(&edit(issue.item_id.clone(), " ")),
        Err(Error::InvalidDraft(_))
    ));
    assert!(matches!(
        cache.enqueue(&edit(issue.item_id.clone(), "A title")),
        Err(Error::CardNotFound(_))
    ));
    assert!(matches!(
        cache.enqueue(&edit(create.item_id().clone(), "A title")),
        Err(Error::CardNotFound(_))
    ));
    assert_eq!(cache.intents(&project).unwrap(), [create]);
}

#[tokio::test]
async fn a_successful_newer_draft_edit_retires_only_the_superseded_field_of_a_refusal() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("superseded-draft-edit", &github).await;
    let create = create_draft(&server_board(&cache, &project), "Todo");
    cache.enqueue(&create).unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();
    let item_id = drafts(&cache.board(&project, None).unwrap().unwrap())[0]
        .1
        .clone();
    let first = Intent::UpdateDraft {
        project_id: project.clone(),
        item_id: item_id.clone(),
        title: Some("First".into()),
        body: Some("First body".into()),
    };
    let second = Intent::UpdateDraft {
        project_id: project.clone(),
        item_id: item_id.clone(),
        title: Some("Second".into()),
        body: None,
    };
    cache.enqueue(&first).unwrap();
    let in_flight = cache.claim_next(&project).unwrap().unwrap();
    cache.enqueue(&second).unwrap();

    cache.fail_draft(in_flight.seq, "Refused").unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();
    let shown = cache.board(&project, None).unwrap().unwrap();
    let card = intent::find_card(&shown, item_id.as_str()).unwrap();

    assert!(
        matches!(&card.content, ItemContent::Draft { title, body: Some(body), edit_error: Some(_), .. } if title == "Second" && body == "First body")
    );
    assert!(
        matches!(&intent::find_card(&server_board(&cache, &project), item_id.as_str()).unwrap().content,
            ItemContent::Draft { title, body: Some(body), .. } if title == "Second" && body.is_empty())
    );
    assert!(matches!(
        cache.intents(&project).unwrap().as_slice(),
        [Intent::UpdateDraft { title: None, body: Some(body), .. }] if body == "First body"
    ));

    cache
        .enqueue(&Intent::UpdateDraft {
            project_id: project.clone(),
            item_id: item_id.clone(),
            title: None,
            body: Some(String::new()),
        })
        .unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();
    let shown = cache.board(&project, None).unwrap().unwrap();
    let card = intent::find_card(&shown, item_id.as_str()).unwrap();

    assert!(
        matches!(&card.content, ItemContent::Draft { title, body: Some(body), edit_error: None, .. } if title == "Second" && body.is_empty())
    );
    assert!(cache.intents(&project).unwrap().is_empty());
}

#[tokio::test]
async fn a_new_draft_is_created_once_then_moved_to_the_top_of_its_column() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("draft", &github).await;
    let intent = create_draft(&server_board(&cache, &project), "In Progress");
    let seq = cache.enqueue(&intent).unwrap();

    assert!(matches!(
        sync::flush(&mut cache, &FakeOffline, &project, |_| {}).await,
        Err(Error::Network(_))
    ));

    let retried = cache.claim_next(&project).unwrap().unwrap();

    assert_eq!(retried.seq, seq);
    assert_eq!(retried.intent, intent);

    cache.release(seq, "offline").unwrap();

    let shown = cache.board(&project, None).unwrap().unwrap();

    assert_eq!(
        drafts(&shown),
        [("In Progress".into(), ItemId("draft:test".into()))]
    );

    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();

    let executed = github.edit(|s| s.executed.clone());
    let new_id = github.edit(|s| {
        let draft = s
            .items
            .iter()
            .find(|i| matches!(i.content, ItemContent::Draft { .. }));

        draft.unwrap().id.clone()
    });

    assert!(matches!(&executed[0], Operation::AddDraftIssue { .. }));
    assert!(
        matches!(&executed[1], Operation::SetSingleSelect { item_id, .. } if *item_id == new_id)
    );
    assert!(matches!(
        &executed[2],
        Operation::MoveItemPosition { item_id, after_id: None, .. } if *item_id == new_id
    ));
    assert_eq!(executed.len(), 3);

    sync_once(&mut cache, &github).await.unwrap();

    let board = cache.board(&project, None).unwrap().unwrap();

    assert_eq!(drafts(&board), [("In Progress".into(), new_id.clone())]);
    assert_eq!(board.columns[1].cards[0].item_id, new_id);
    assert!(cache.intents(&project).unwrap().is_empty());
}

#[tokio::test]
async fn a_draft_left_in_flight_waits_for_the_next_sync_to_decide() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("draft-unknown", &github).await;
    let intent = create_draft(&server_board(&cache, &project), "Todo");

    cache.enqueue(&intent).unwrap();

    // The process dies between the claim and the ack, so GitHub may or may not have it.
    assert!(cache.claim_next(&project).unwrap().is_some());

    cache.reset_in_flight().unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();

    assert!(github.edit(|s| s.executed.is_empty()));
    assert_eq!(
        cache.board(&project, None).unwrap().unwrap().pending_count,
        1
    );

    // GitHub never got it: the sync puts the row back in the queue.
    sync_once(&mut cache, &github).await.unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();

    assert_eq!(
        github.edit(|s| s
            .executed
            .iter()
            .filter(|o| matches!(o, Operation::AddDraftIssue { .. }))
            .count()),
        1
    );

    // GitHub has it: the sync drops the row.
    cache.enqueue(&intent).unwrap();

    assert!(cache.claim_next(&project).unwrap().is_some());

    cache.reset_in_flight().unwrap();
    sync_once(&mut cache, &github).await.unwrap();

    assert!(cache.intents(&project).unwrap().is_empty());

    let board = cache.board(&project, None).unwrap().unwrap();

    assert_eq!(drafts(&board).len(), 1);
}

#[tokio::test]
async fn adding_an_existing_item_reuses_the_link_when_status_needs_retry() {
    use crate::domain::ContentId;
    use crate::intent::ProjectItemStatus;

    let github = FakeGithub::new();
    let (path, mut cache, project) = synced("link-status-retry", &github).await;
    let meta = cache.meta(&project).unwrap().unwrap();
    let status = meta
        .fields
        .iter()
        .find(|field| field.name == "Status")
        .unwrap();
    let choice = ProjectItemStatus {
        field_id: status.id.clone(),
        option_id: status.options.as_ref().unwrap()[1].id.clone(),
    };
    let content = ContentId("I_existing_link".into());
    let intent = Intent::AddExisting {
        project_id: project.clone(),
        item_id: ItemId(format!("existing:{content}")),
        content_id: content.clone(),
        status: Some(choice.clone()),
        linked_item_id: None,
    };

    let seq = cache.enqueue(&intent).unwrap();
    assert_eq!(cache.enqueue(&intent).unwrap(), seq);
    github.edit(|state| state.fail_project_status = true);
    assert!(matches!(
        sync::flush(&mut cache, &github, &project, |_| {}).await,
        Err(Error::ProjectItemStatus(_))
    ));
    let before = github.edit(|state| {
        state
            .items
            .iter()
            .find(|item| matches!(&item.content, ItemContent::Issue { id, .. } if id == &content))
            .unwrap()
            .clone()
    });
    assert!(before.single_selects.is_empty());
    assert_eq!(cache.pending_count(&project).unwrap(), 1);
    drop(cache);

    let mut cache = Cache::open(&path).unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();

    let (_, items) = cache.snapshot(&project).unwrap().unwrap();
    let matching = items
        .iter()
        .filter(|item| matches!(&item.content, ItemContent::Issue { id, .. } if id == &content))
        .collect::<Vec<_>>();
    assert_eq!(matching.len(), 1);
    assert_eq!(matching[0].id, before.id);
    assert_eq!(matching[0].content, before.content);
    assert_eq!(
        matching[0].single_selects,
        [(choice.field_id, choice.option_id)]
    );
    assert_eq!(
        github.edit(|state| state
            .executed
            .iter()
            .filter(|operation| matches!(operation, Operation::AddExistingItem { .. }))
            .count()),
        1
    );
    assert_eq!(cache.pending_count(&project).unwrap(), 0);
}

#[tokio::test]
async fn a_new_link_restores_an_archived_card_without_changing_its_properties() {
    let github = FakeGithub::new();
    let (item, content) = github.edit(|state| {
        let item = state
            .items
            .iter_mut()
            .find(|item| matches!(item.content, ItemContent::PullRequest { .. }))
            .unwrap();
        item.archived = true;
        let ItemContent::PullRequest { id, .. } = &item.content else {
            unreachable!()
        };
        (item.clone(), id.clone())
    });
    let (path, mut cache, project) = synced("restore-linked-card", &github).await;

    cache
        .enqueue(&Intent::AddExisting {
            project_id: project.clone(),
            item_id: ItemId(format!("existing:{content}")),
            content_id: content,
            status: None,
            linked_item_id: None,
        })
        .unwrap();
    let engine = sync::spawn(
        cache,
        github,
        config(SyncInterval::Manual, true),
        Arc::new(SystemClock),
    );
    let mut events = engine.subscribe();
    engine.send(SyncCommand::Flush).await;
    tokio::time::timeout(Duration::from_secs(2), until_synced(&mut events))
        .await
        .unwrap();
    engine.shutdown().await;

    let cache = Cache::open(&path).unwrap();
    let (_, items) = cache.snapshot(&project).unwrap().unwrap();
    let restored = items
        .iter()
        .find(|candidate| candidate.id == item.id)
        .unwrap();
    assert!(!restored.archived);
    assert_eq!(restored.single_selects, item.single_selects);
    assert_eq!(restored.content, item.content);
}

#[tokio::test]
async fn removing_one_project_card_keeps_the_issue_and_its_other_project_card() {
    let github = FakeGithub::new();
    let (_, mut cache, project) = synced("remove-one-project-card", &github).await;
    let (mut other, items) = cache.snapshot(&project).unwrap().unwrap();
    let item = items
        .into_iter()
        .find(|item| matches!(item.content, ItemContent::Issue { .. }))
        .unwrap();
    let mut other_card = item.clone();
    other.id = ProjectId("PVT_other".into());
    other.number += 1;
    other.fields.clear();
    other.views.clear();
    other_card.id = ItemId("PVTI_other".into());
    other_card.single_selects.clear();
    cache
        .write_snapshot(&other, &[other_card.clone()], false)
        .unwrap();

    cache
        .enqueue(&Intent::RemoveFromProject {
            project_id: project.clone(),
            item_id: item.id.clone(),
        })
        .unwrap();
    sync::flush(&mut cache, &github, &project, |_| {})
        .await
        .unwrap();
    sync_once(&mut cache, &github).await.unwrap();

    let (_, items) = cache.snapshot(&project).unwrap().unwrap();
    assert!(!items.iter().any(|candidate| candidate.id == item.id));
    assert_eq!(cache.snapshot(&other.id).unwrap().unwrap().1, [other_card]);
}
