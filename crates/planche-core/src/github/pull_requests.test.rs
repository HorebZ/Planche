use super::*;

fn data(viewer: &str, url: &str) -> wire::PullRequestsData {
    serde_json::from_value(json!({
        "viewer": { "id": viewer },
        "review": { "nodes": [null, {
            "id": "PR_1", "number": 7, "title": "Add the view", "url": url, "body": "Body",
            "isDraft": false, "updatedAt": "2026-12-01T10:00:00Z",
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
        }] },
        "teamReview": { "nodes": [] },
        "created": { "nodes": [] },
    }))
    .unwrap()
}

#[test]
fn pull_requests_keep_decided_reviews_and_skip_missing_nodes() {
    let account = UserId("U_1".into());

    let pulls = convert(&account, data("U_1", "https://github.com/acme/app/pull/7")).unwrap();

    assert_eq!(pulls.review.len(), 1);
    let pull = &pulls.review[0];
    assert_eq!(pull.repository, "acme/app");
    assert_eq!(pull.head, "feat/view");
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
        convert(&account, data("U_2", "https://github.com/acme/app/pull/7")),
        Err(Error::Unauthorized)
    ));
    assert!(matches!(
        convert(&account, data("U_1", "https://example.com/acme/app/pull/7")),
        Err(Error::Decode(_))
    ));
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
