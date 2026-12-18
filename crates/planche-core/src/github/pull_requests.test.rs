use super::*;

fn node(id: &str, url: &str) -> Value {
    json!({
        "id": id, "number": 7, "title": "Add the view", "url": url, "body": "Body",
        "state": "OPEN", "isDraft": false, "updatedAt": "2026-12-01T10:00:00Z",
        "additions": 29, "deletions": 3, "changedFiles": 4,
        "baseRefName": "main", "headRefName": "feat/view",
        "reviewDecision": "REVIEW_REQUIRED",
        "repository": { "nameWithOwner": "acme/app" },
        "author": { "login": "ada", "avatarUrl": "https://avatars.githubusercontent.com/u/1" },
        "labels": { "nodes": [{ "id": "L_1", "name": "bug", "color": "d73a4a" }] },
        "latestOpinionatedReviews": { "nodes": [
            { "state": "APPROVED", "author": { "login": "bob", "avatarUrl": "https://avatars.githubusercontent.com/u/2" } },
            { "state": "DISMISSED", "author": { "login": "eve", "avatarUrl": "https://avatars.githubusercontent.com/u/3" } },
            { "state": "CHANGES_REQUESTED", "author": null },
        ] },
        "commits": { "nodes": [{ "commit": { "statusCheckRollup": { "state": "FAILURE" } } }] },
    })
}

fn page(issue_count: u32, nodes: Vec<Value>) -> Value {
    json!({ "issueCount": issue_count, "nodes": nodes })
}

fn searches(viewer: &str, groups: &[(&str, Value)]) -> wire::PullRequestsData {
    let mut data = json!({
        "viewer": { "id": viewer, "login": "me" },
        "review": page(0, vec![]),
        "teamReview": page(0, vec![]),
        "reviewing": page(0, vec![]),
        "reviewed": page(0, vec![]),
        "open": page(0, vec![]),
        "draft": page(0, vec![]),
        "merged": page(0, vec![]),
        "closed": page(0, vec![]),
    });

    for (name, value) in groups {
        data[*name] = value.clone();
    }

    serde_json::from_value(data).unwrap()
}

fn data(viewer: &str, url: &str) -> wire::PullRequestsData {
    searches(
        viewer,
        &[("review", page(1, vec![Value::Null, node("PR_1", url)]))],
    )
}

fn reviewed_by_me(id: &str, state: &str, decision: &str, updated_at: &str) -> Value {
    let mut pull = node(id, "https://github.com/acme/app/pull/7");

    pull["state"] = json!(state);
    pull["updatedAt"] = json!(updated_at);
    pull["latestOpinionatedReviews"]["nodes"] = json!([
        { "state": decision, "author": { "login": "me", "avatarUrl": "" } },
    ]);

    pull
}

#[test]
fn pull_requests_keep_decided_reviews_and_skip_missing_nodes() {
    let account = UserId("U_1".into());

    let pulls = convert(
        &account,
        data("U_1", "https://github.com/acme/app/pull/7"),
        "2026-11-17",
    )
    .unwrap();

    assert_eq!(pulls.review.total, 1);
    assert_eq!(pulls.review.entries.len(), 1);
    let pull = &pulls.review.entries[0];
    assert_eq!(pull.repository, "acme/app");
    assert_eq!(pull.head, "feat/view");
    assert_eq!(pull.state, PullRequestState::Open);
    assert_eq!(pull.review_decision, Some(ReviewDecision::ReviewRequired));
    assert_eq!(pull.labels[0].name, "bug");
    assert_eq!(pull.reviews.len(), 1);
    assert_eq!(pull.reviews[0].author.login, "bob");
    assert_eq!(pull.reviews[0].decision, ReviewDecision::Approved);
}

#[test]
fn pull_requests_reject_another_account_and_a_foreign_url() {
    let account = UserId("U_1".into());

    assert!(matches!(
        convert(
            &account,
            data("U_2", "https://github.com/acme/app/pull/7"),
            "2026-11-17"
        ),
        Err(Error::Unauthorized)
    ));
    assert!(matches!(
        convert(
            &account,
            data("U_1", "https://example.com/acme/app/pull/7"),
            "2026-11-17"
        ),
        Err(Error::Decode(_))
    ));
}

#[test]
fn an_open_pull_request_reviewed_without_approval_is_in_reviewing_and_moves_to_done_once_approved_or_closed()
 {
    let account = UserId("U_1".into());
    let data = searches(
        "U_1",
        &[
            (
                "reviewing",
                page(
                    4,
                    vec![
                        reviewed_by_me(
                            "PR_COMMENTED",
                            "OPEN",
                            "CHANGES_REQUESTED",
                            "2026-12-10T10:00:00Z",
                        ),
                        reviewed_by_me("PR_APPROVED", "OPEN", "APPROVED", "2026-12-12T10:00:00Z"),
                        reviewed_by_me(
                            "PR_OLD_APPROVAL",
                            "OPEN",
                            "APPROVED",
                            "2026-10-01T10:00:00Z",
                        ),
                    ],
                ),
            ),
            (
                "reviewed",
                page(
                    2,
                    vec![reviewed_by_me(
                        "PR_CLOSED",
                        "MERGED",
                        "CHANGES_REQUESTED",
                        "2026-12-14T10:00:00Z",
                    )],
                ),
            ),
        ],
    );

    let pulls = convert(&account, data, "2026-11-17").unwrap();

    let ids = |group: &PullRequestGroup| -> Vec<String> {
        group.entries.iter().map(|pull| pull.id.0.clone()).collect()
    };
    assert_eq!(ids(&pulls.reviewing), ["PR_COMMENTED"]);
    // One pull request beyond the fetched page still counts as under review.
    assert_eq!(pulls.reviewing.total, 2);
    assert_eq!(ids(&pulls.done), ["PR_CLOSED", "PR_APPROVED"]);
    assert_eq!(pulls.done.total, 3);
    assert_eq!(pulls.done.entries[0].state, PullRequestState::Merged);
}

#[test]
fn a_row_reads_the_checks_of_its_last_commit_and_none_when_github_hides_them() {
    let account = UserId("U_1".into());
    let url = "https://github.com/acme/app/pull/7";
    let mut pending = node("PR_PENDING", url);
    let mut hidden = node("PR_HIDDEN", url);
    let mut green = node("PR_GREEN", url);

    pending["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["state"] = json!("PENDING");
    hidden["commits"] = Value::Null;
    green["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["state"] = json!("SUCCESS");
    let data = searches(
        "U_1",
        &[(
            "open",
            page(4, vec![node("PR_FAILED", url), pending, hidden, green]),
        )],
    );

    let pulls = convert(&account, data, "2026-11-17").unwrap();

    let checks: Vec<_> = pulls.open.entries.iter().map(|pull| pull.checks).collect();
    assert_eq!(
        checks,
        [
            Some(CheckState::Failure),
            Some(CheckState::Pending),
            None,
            Some(CheckState::Success)
        ]
    );
}

#[test]
fn merged_and_closed_searches_keep_the_last_30_days() {
    let variables = super::searches("2026-11-17");

    assert!(
        variables["merged"]
            .as_str()
            .unwrap()
            .contains("merged:>=2026-11-17")
    );
    assert!(
        variables["closed"]
            .as_str()
            .unwrap()
            .contains("is:unmerged")
    );
    assert!(
        variables["closed"]
            .as_str()
            .unwrap()
            .contains("closed:>=2026-11-17")
    );
    assert!(
        variables["reviewed"]
            .as_str()
            .unwrap()
            .contains("reviewed-by:@me")
    );
    assert_eq!(date_days_ago(1_797_465_600, 30), "2026-11-17");
    assert_eq!(date_days_ago(951_782_400, 1), "2000-02-28");
}

#[test]
fn pull_request_detail_merges_reviews_with_requests_and_groups_checks_and_files() {
    let node: wire::PullRequestDetailNode = serde_json::from_value(json!({
        "id": "PR_1",
        "mergeable": "MERGEABLE",
        "mergeStateStatus": "BEHIND",
        "author": { "login": "ada" },
        "reviewRequests": { "nodes": [
            { "requestedReviewer": { "__typename": "Team", "name": "Core" } },
            { "requestedReviewer": { "__typename": "User", "login": "bob", "avatarUrl": "https://avatars.githubusercontent.com/u/2" } },
            { "requestedReviewer": null },
        ] },
        "latestReviews": { "nodes": [
            { "state": "APPROVED", "author": { "__typename": "User", "login": "bob", "avatarUrl": "" } },
            { "state": "COMMENTED", "author": { "__typename": "User", "login": "ada", "avatarUrl": "" } },
            { "state": "COMMENTED", "author": { "__typename": "Bot", "login": "cursor", "avatarUrl": "" } },
            { "state": "CHANGES_REQUESTED", "author": { "__typename": "User", "login": "eve", "avatarUrl": "" } },
            { "state": "DISMISSED", "author": { "__typename": "User", "login": "dan", "avatarUrl": "" } },
        ] },
        "files": { "totalCount": 120, "nodes": [
            { "path": "src/board/Card.tsx", "additions": 20, "deletions": 1 },
            { "path": "src/board/Card.test.tsx", "additions": 9, "deletions": 2 },
            { "path": "crates/core/tests/sync.rs", "additions": 4, "deletions": 0 },
            { "path": "src/latest_contest.rs", "additions": 1, "deletions": 0 },
        ] },
        "commits": { "nodes": [{ "commit": { "statusCheckRollup": {
            "state": "FAILURE",
            "contexts": {
                "checkRunCountsByState": [
                    { "state": "SUCCESS", "count": 42 }, { "state": "SKIPPED", "count": 52 },
                    { "state": "NEUTRAL", "count": 1 }, { "state": "FAILURE", "count": 2 },
                    { "state": "IN_PROGRESS", "count": 3 },
                ],
                "statusContextCountsByState": [
                    { "state": "SUCCESS", "count": 8 }, { "state": "PENDING", "count": 1 },
                ],
            },
        } } }] },
    }))
    .unwrap();

    let detail = detail(&ContentId("PR_1".into()), node);

    let reviewers: Vec<_> = detail
        .reviewers
        .iter()
        .map(|reviewer| (reviewer.name.as_str(), reviewer.kind, reviewer.state))
        .collect();
    assert_eq!(
        reviewers,
        [
            ("cursor", ReviewerKind::Agent, ReviewerState::Commented),
            ("eve", ReviewerKind::User, ReviewerState::ChangesRequested),
            ("Core", ReviewerKind::Team, ReviewerState::Pending),
            ("bob", ReviewerKind::User, ReviewerState::Pending),
        ]
    );
    assert_eq!(
        detail.checks,
        Some(PullRequestChecks {
            state: CheckState::Failure,
            passed: 50,
            failed: 2,
            pending: 4,
            skipped: 53,
        })
    );
    assert_eq!(detail.branch, Some(BranchState::Behind));
    assert_eq!(detail.file_count, 120);
    let tests: Vec<_> = detail.files.iter().map(|file| file.test).collect();
    assert_eq!(tests, [false, true, true, false]);
}

#[test]
fn pull_request_detail_leaves_out_the_sections_github_refuses() {
    let node: wire::PullRequestDetailNode =
        serde_json::from_value(json!({ "id": "PR_1", "mergeable": "CONFLICTING" })).unwrap();

    let detail = detail(&ContentId("PR_1".into()), node);

    assert!(detail.reviewers.is_empty());
    assert_eq!(detail.checks, None);
    assert_eq!(detail.branch, Some(BranchState::Conflicts));
    assert!(detail.files.is_empty());
}

#[test]
fn pull_request_detail_builds_the_timeline_and_its_threads() {
    let comment = |id: &str, review: &str| {
        json!({
            "id": id, "createdAt": "2026-11-05T10:00:00Z", "body": "Rename this.",
            "diffHunk": "@@ -1 +1 @@\n-old\n+new", "author": { "login": "eve", "avatarUrl": "" },
            "pullRequestReview": { "id": review },
        })
    };
    let node: wire::PullRequestDetailNode = serde_json::from_value(json!({
        "id": "PR_1",
        "state": "OPEN",
        "headRefOid": "abc123",
        "mergeStateStatus": "CLEAN",
        "viewerCanClose": true,
        "repository": { "viewerPermission": "WRITE", "viewerDefaultMergeMethod": "SQUASH" },
        "timelineItems": { "nodes": [
            { "__typename": "PullRequestCommit", "id": "C_1", "commit": {
                "abbreviatedOid": "abc123", "messageHeadline": "fix: sync", "committedDate": "2026-11-05T09:00:00Z",
                "author": { "user": { "login": "octocat", "avatarUrl": "" } },
            } },
            { "__typename": "PullRequestReview", "id": "R_1", "createdAt": "2026-11-05T10:00:00Z",
              "body": "", "state": "CHANGES_REQUESTED", "author": { "login": "eve", "avatarUrl": "" } },
            { "__typename": "PullRequestReview", "id": "R_reply", "createdAt": "2026-11-05T11:00:00Z",
              "body": "", "state": "COMMENTED", "author": { "login": "octocat", "avatarUrl": "" } },
            { "__typename": "IssueComment", "id": "IC_1", "createdAt": "2026-11-05T12:00:00Z",
              "body": "Hidden", "isMinimized": true, "author": null },
            { "__typename": "PullRequestReview", "id": "R_mine", "createdAt": "2026-11-05T13:00:00Z",
              "body": "", "state": "PENDING", "author": { "login": "me", "avatarUrl": "" } },
            { "__typename": "UnknownEvent", "id": "E_1", "createdAt": "2026-11-05T14:00:00Z" },
            null,
        ] },
        "reviewThreads": { "nodes": [{
            "id": "T_1", "isResolved": true, "isOutdated": true, "path": "src/sync.rs",
            "line": null, "originalLine": 12, "diffSide": "RIGHT",
            "viewerCanReply": true, "viewerCanResolve": false, "viewerCanUnresolve": true,
            "comments": { "nodes": [comment("RC_1", "R_1"), comment("RC_2", "R_reply")] },
        }] },
    }))
    .unwrap();

    let detail = detail(&ContentId("PR_1".into()), node);

    let timeline: Vec<_> = detail
        .timeline
        .iter()
        .map(|event| (event.id.as_str(), event.kind, event.body.as_deref()))
        .collect();
    assert_eq!(
        timeline,
        [
            (
                "C_1",
                PullRequestEventKind::Commit,
                Some("abc123 fix: sync")
            ),
            ("R_1", PullRequestEventKind::ChangesRequested, None),
            ("IC_1", PullRequestEventKind::Comment, None),
            ("R_mine", PullRequestEventKind::PendingReview, None),
        ]
    );
    assert!(detail.pending_review);
    assert!(detail.can_merge && detail.can_close && !detail.can_reopen);
    assert_eq!(detail.merge_method, MergeMethod::Squash);
    assert_eq!(detail.head, "abc123");

    let thread = &detail.threads[0];
    assert_eq!(thread.review.as_deref(), Some("R_1"));
    assert_eq!((thread.line, thread.side), (Some(12), DiffSide::Right));
    assert!(thread.resolved && thread.outdated && thread.can_resolve);
    assert_eq!(thread.comments.len(), 2);
}

#[test]
fn pull_request_actions_name_their_mutation() {
    let content = ContentId("PR_1".into());
    let review = |pending| PullRequestAction::Review {
        event: ReviewEvent::Approve,
        body: String::new(),
        pending,
    };

    let (name, variables) = operation(&content, &review(false)).unwrap();
    assert_eq!(name, "AddPullRequestReview");
    assert_eq!(
        variables,
        json!({ "id": "PR_1", "event": "APPROVE", "body": "" })
    );

    assert_eq!(
        operation(&content, &review(true)).unwrap().0,
        "SubmitPullRequestReview"
    );

    let (name, variables) = operation(
        &content,
        &PullRequestAction::Merge {
            method: MergeMethod::Squash,
            head: "abc123".into(),
        },
    )
    .unwrap();
    assert_eq!(name, "MergePullRequest");
    assert_eq!(
        variables,
        json!({ "id": "PR_1", "method": "SQUASH", "head": "abc123" })
    );

    let (name, variables) = operation(
        &content,
        &PullRequestAction::Thread {
            path: "src/sync.rs".into(),
            line: 12,
            side: DiffSide::Left,
            body: "Why?".into(),
        },
    )
    .unwrap();
    assert_eq!(name, "AddPullRequestReviewThread");
    assert_eq!(variables["side"], "LEFT");

    assert_eq!(
        operation(
            &content,
            &PullRequestAction::Resolve {
                thread: "T_1".into(),
                resolved: false
            }
        )
        .unwrap()
        .0,
        "UnresolveReviewThread"
    );
    assert!(operation(&content, &PullRequestAction::Comment { body: "  ".into() }).is_err());
}

#[test]
fn a_file_viewed_on_github_arrives_reviewed_and_one_changed_since_arrives_unchecked() {
    let node: wire::PullRequestDetailNode = serde_json::from_value(json!({
        "id": "PR_1",
        "files": { "totalCount": 3, "nodes": [
            { "path": "src/sync.rs", "additions": 4, "deletions": 1, "viewerViewedState": "VIEWED" },
            { "path": "src/board.rs", "additions": 2, "deletions": 0, "viewerViewedState": "DISMISSED" },
            { "path": "src/card.rs", "additions": 1, "deletions": 1, "viewerViewedState": "UNVIEWED" },
        ] },
    }))
    .unwrap();

    let detail = detail(&ContentId("PR_1".into()), node);

    let viewed: Vec<_> = detail
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.viewed))
        .collect();
    assert_eq!(
        viewed,
        [
            ("src/sync.rs", true),
            ("src/board.rs", false),
            ("src/card.rs", false)
        ]
    );
}

#[test]
fn checking_reviewed_marks_the_file_as_viewed_on_github_and_unchecking_clears_it() {
    let content = ContentId("PR_1".into());
    let view = |viewed| PullRequestAction::View {
        path: "src/sync.rs".into(),
        viewed,
    };

    let (name, variables) = operation(&content, &view(true)).unwrap();
    assert_eq!(name, "MarkFileAsViewed");
    assert_eq!(variables, json!({ "id": "PR_1", "path": "src/sync.rs" }));

    assert_eq!(
        operation(&content, &view(false)).unwrap().0,
        "UnmarkFileAsViewed"
    );
}

#[test]
fn a_lockfile_or_a_generated_types_file_is_generated() {
    for path in [
        "bun.lock",
        "app/package-lock.json",
        "Cargo.lock",
        "web/yarn.lock",
        "pnpm-lock.yaml",
        "src/__generated__/schema.ts",
        "api/types.generated.ts",
        "proto/Generated/Model.swift",
    ] {
        assert!(is_generated(path), "{path}");
    }

    for path in [
        "src/lock.rs",
        "docs/locking.md",
        "src/sync.rs",
        "Cargo.toml",
    ] {
        assert!(!is_generated(path), "{path}");
    }
}
