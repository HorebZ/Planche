use super::*;
use crate::domain::{
    Author, BranchState, CheckState, DiffSide, MergeMethod, PullRequestAction, PullRequestChecks,
    PullRequestDetail, PullRequestEntry, PullRequestEvent, PullRequestEventKind, PullRequestFile,
    PullRequestPatch, PullRequestReview, PullRequestReviewer, PullRequests, ReviewComment,
    ReviewDecision, ReviewEvent, ReviewThread, ReviewerKind, ReviewerState,
};

const DOCUMENT: &str = include_str!("../../graphql/pull_requests.graphql");

pub async fn pull_requests(client: &GithubClient, account: &UserId) -> Result<PullRequests> {
    let data = client
        .query::<wire::PullRequestsData>(DOCUMENT, "PullRequests", json!({}))
        .await?
        .data;

    convert(account, data)
}

fn convert(account: &UserId, data: wire::PullRequestsData) -> Result<PullRequests> {
    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }

    Ok(PullRequests {
        review: entries(data.review)?,
        team_review: entries(data.team_review)?,
        created: entries(data.created)?,
    })
}

fn entries(nodes: wire::Nodes<wire::PullRequestEntry>) -> Result<Vec<PullRequestEntry>> {
    nodes.nodes.into_iter().flatten().map(entry).collect()
}

fn entry(node: wire::PullRequestEntry) -> Result<PullRequestEntry> {
    let repository = node.repository.name_with_owner;
    crate::repositories::repository_reference(&repository)?;

    // The webview opens this URL, so it must be the pull request GitHub describes.
    if node.id.is_empty()
        || node.number == 0
        || node.url != format!("https://github.com/{repository}/pull/{}", node.number)
    {
        return Err(Error::Decode("invalid pull request".into()));
    }

    Ok(PullRequestEntry {
        id: ContentId(node.id),
        repository,
        number: node.number,
        title: node.title,
        url: node.url,
        body: node.body,
        author: node.author.map(author),
        is_draft: node.is_draft,
        updated_at: node.updated_at,
        additions: node.additions,
        deletions: node.deletions,
        changed_files: node.changed_files,
        base: node.base_ref_name,
        head: node.head_ref_name,
        review_decision: node.review_decision.as_deref().and_then(decision),
        labels: node
            .labels
            .into_iter()
            .flat_map(|labels| labels.nodes)
            .flatten()
            .map(|label| Label {
                id: label.id,
                name: label.name,
                color: label.color,
            })
            .collect(),
        reviews: node
            .latest_opinionated_reviews
            .into_iter()
            .flat_map(|reviews| reviews.nodes)
            .flatten()
            .filter_map(|review| {
                Some(PullRequestReview {
                    author: author(review.author?),
                    decision: decision(&review.state)?,
                })
            })
            .collect(),
    })
}

fn author(author: wire::Author) -> Author {
    Author {
        login: author.login,
        avatar_url: author.avatar_url,
    }
}

/// Dismissed reviews and unknown states carry no decision.
fn decision(state: &str) -> Option<ReviewDecision> {
    match state {
        "APPROVED" => Some(ReviewDecision::Approved),
        "CHANGES_REQUESTED" => Some(ReviewDecision::ChangesRequested),
        "REVIEW_REQUIRED" => Some(ReviewDecision::ReviewRequired),
        _ => None,
    }
}

pub async fn pull_request_detail(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
) -> Result<Option<PullRequestDetail>> {
    let data = client
        .query_allow::<wire::PullRequestDetailData>(
            "PullRequestDetail",
            DOCUMENT,
            json!({ "id": content }),
            // The GitHub App cannot read checks or teams. Those sections are then left out.
            |error| {
                error.path.as_ref().is_some_and(|path| {
                    matches!(
                        path.get(1).and_then(|step| step.as_str()),
                        Some("commits" | "reviewRequests" | "timelineItems")
                    )
                })
            },
        )
        .await?
        .data;

    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }

    Ok(data
        .node
        .filter(|node| node.id.as_deref() == Some(content.as_str()))
        .map(|node| detail(content, node)))
}

fn detail(content: &ContentId, node: wire::PullRequestDetailNode) -> PullRequestDetail {
    let author = node.author.and_then(|author| author.login);
    let mut reviewers: Vec<PullRequestReviewer> = node
        .latest_reviews
        .into_iter()
        .flat_map(|reviews| reviews.nodes)
        .flatten()
        .filter_map(|review| {
            let state = match review.state.as_str() {
                "APPROVED" => ReviewerState::Approved,
                "CHANGES_REQUESTED" => ReviewerState::ChangesRequested,
                "COMMENTED" => ReviewerState::Commented,
                _ => return None,
            };

            reviewer(review.author?, state)
        })
        // An author who answers a review thread is not a reviewer.
        .filter(|reviewer| Some(&reviewer.name) != author.as_ref())
        .collect();

    for request in node
        .review_requests
        .into_iter()
        .flat_map(|requests| requests.nodes)
        .flatten()
    {
        let Some(requested) = request
            .requested_reviewer
            .and_then(|requested| reviewer(requested, ReviewerState::Pending))
        else {
            continue;
        };

        // A new request supersedes the earlier review of the same reviewer.
        reviewers.retain(|known| known.kind != requested.kind || known.name != requested.name);
        reviewers.push(requested);
    }

    let files = node.files;
    let threads: Vec<ReviewThread> = node
        .review_threads
        .into_iter()
        .flat_map(|threads| threads.nodes)
        .flatten()
        .filter_map(thread)
        .collect();
    let started: HashSet<&str> = threads
        .iter()
        .filter_map(|thread| thread.review.as_deref())
        .collect();
    let timeline: Vec<PullRequestEvent> = node
        .timeline_items
        .into_iter()
        .flat_map(|items| items.nodes)
        .flatten()
        .filter_map(|item| event(item, &started))
        .collect();
    let state = match node.state.as_deref() {
        Some("MERGED") => PullRequestState::Merged,
        Some("CLOSED") => PullRequestState::Closed,
        _ => PullRequestState::Open,
    };
    let repository = node.repository;

    PullRequestDetail {
        id: content.clone(),
        state,
        own: node.viewer_did_author,
        head: node.head_ref_oid.unwrap_or_default(),
        // GitHub has no "viewer can merge" field. Write access and a clean merge state stand in.
        can_merge: state == PullRequestState::Open
            && !node.is_draft
            && matches!(
                repository
                    .as_ref()
                    .and_then(|repository| repository.viewer_permission.as_deref()),
                Some("ADMIN" | "MAINTAIN" | "WRITE")
            )
            && matches!(
                node.merge_state_status.as_deref(),
                Some("CLEAN" | "HAS_HOOKS" | "UNSTABLE")
            ),
        merge_method: match repository
            .and_then(|repository| repository.viewer_default_merge_method)
            .as_deref()
        {
            Some("SQUASH") => MergeMethod::Squash,
            Some("REBASE") => MergeMethod::Rebase,
            _ => MergeMethod::Merge,
        },
        can_close: node.viewer_can_close && state == PullRequestState::Open,
        can_reopen: node.viewer_can_reopen && state == PullRequestState::Closed,
        pending_review: timeline
            .iter()
            .any(|event| event.kind == PullRequestEventKind::PendingReview),
        timeline,
        threads,
        reviewers,
        checks: node
            .commits
            .into_iter()
            .flat_map(|commits| commits.nodes)
            .flatten()
            .find_map(|commit| commit.commit?.status_check_rollup)
            .map(checks),
        branch: match (
            node.merge_state_status.as_deref(),
            node.mergeable.as_deref(),
        ) {
            (Some("DIRTY"), _) | (_, Some("CONFLICTING")) => Some(BranchState::Conflicts),
            (Some("BEHIND"), _) => Some(BranchState::Behind),
            (_, Some("MERGEABLE")) => Some(BranchState::Mergeable),
            _ => None,
        },
        file_count: files.as_ref().map_or(0, |files| files.total_count),
        files: files
            .into_iter()
            .flat_map(|files| files.nodes)
            .flatten()
            .map(|file| PullRequestFile {
                test: is_test(&file.path),
                path: file.path,
                additions: file.additions,
                deletions: file.deletions,
            })
            .collect(),
    }
}

fn thread(node: wire::ReviewThread) -> Option<ReviewThread> {
    let mut comments = node.comments.nodes.into_iter().flatten().peekable();
    let first = comments.peek()?;
    let review = first
        .pull_request_review
        .as_ref()
        .map(|review| review.id.clone());
    let hunk = first.diff_hunk.clone();

    Some(ReviewThread {
        id: node.id,
        review,
        path: node.path,
        line: node.line.or(node.original_line),
        side: if node.diff_side == "LEFT" {
            DiffSide::Left
        } else {
            DiffSide::Right
        },
        resolved: node.is_resolved,
        outdated: node.is_outdated,
        can_reply: node.viewer_can_reply,
        can_resolve: if node.is_resolved {
            node.viewer_can_unresolve
        } else {
            node.viewer_can_resolve
        },
        hunk,
        comments: comments
            .map(|comment| ReviewComment {
                id: comment.id,
                author: comment.author.map(author),
                created_at: comment.created_at,
                body: comment.body,
            })
            .collect(),
    })
}

fn event(item: wire::TimelineItem, started: &HashSet<&str>) -> Option<PullRequestEvent> {
    let id = item.id?;
    let (kind, actor, created_at, body) = match item.kind.as_str() {
        "IssueComment" => (
            PullRequestEventKind::Comment,
            item.author,
            item.created_at?,
            item.body.filter(|_| !item.is_minimized),
        ),
        "PullRequestReview" => {
            let body = item.body.filter(|body| !body.trim().is_empty());
            let kind = match item.state.as_deref()? {
                "APPROVED" => PullRequestEventKind::Approved,
                "CHANGES_REQUESTED" => PullRequestEventKind::ChangesRequested,
                "PENDING" => PullRequestEventKind::PendingReview,
                _ => PullRequestEventKind::Reviewed,
            };

            // A reply to a thread makes a review with no text and no thread of its own.
            if kind == PullRequestEventKind::Reviewed
                && body.is_none()
                && !started.contains(id.as_str())
            {
                return None;
            }

            (kind, item.author, item.created_at?, body)
        }
        "PullRequestCommit" => {
            let commit = item.commit?;

            (
                PullRequestEventKind::Commit,
                commit.author.and_then(|author| author.user),
                commit.committed_date,
                Some(format!(
                    "{} {}",
                    commit.abbreviated_oid, commit.message_headline
                )),
            )
        }
        kind => (
            match kind {
                "MergedEvent" => PullRequestEventKind::Merged,
                "ClosedEvent" => PullRequestEventKind::Closed,
                "ReopenedEvent" => PullRequestEventKind::Reopened,
                "HeadRefForcePushedEvent" => PullRequestEventKind::ForcePushed,
                "ReadyForReviewEvent" => PullRequestEventKind::ReadyForReview,
                _ => return None,
            },
            item.actor,
            item.created_at?,
            None,
        ),
    };

    Some(PullRequestEvent {
        id,
        kind,
        author: actor.map(author),
        created_at,
        body,
    })
}

/// The mutation and the variables that apply one action.
fn operation(
    content: &ContentId,
    action: &PullRequestAction,
) -> Result<(&'static str, serde_json::Value)> {
    let text = |body: &str| {
        if body.trim().is_empty() {
            Err(Error::Decode("the comment is empty".into()))
        } else {
            Ok(body.to_owned())
        }
    };

    Ok(match action {
        PullRequestAction::Comment { body } => (
            "AddPullRequestComment",
            json!({ "id": content, "body": text(body)? }),
        ),
        PullRequestAction::Review {
            event,
            body,
            pending,
        } => (
            // GitHub keeps one unpublished review for each reviewer, so a second one is refused.
            if *pending {
                "SubmitPullRequestReview"
            } else {
                "AddPullRequestReview"
            },
            json!({
                "id": content,
                "event": match event {
                    ReviewEvent::Approve => "APPROVE",
                    ReviewEvent::RequestChanges => "REQUEST_CHANGES",
                    ReviewEvent::Comment => "COMMENT",
                },
                "body": body,
            }),
        ),
        PullRequestAction::Thread {
            path,
            line,
            side,
            body,
        } => (
            "AddPullRequestReviewThread",
            json!({
                "id": content,
                "path": path,
                "line": line,
                "side": match side {
                    DiffSide::Left => "LEFT",
                    DiffSide::Right => "RIGHT",
                },
                "body": text(body)?,
            }),
        ),
        PullRequestAction::Reply { thread, body } => (
            "AddPullRequestReviewThreadReply",
            json!({ "thread": thread, "body": text(body)? }),
        ),
        PullRequestAction::Resolve { thread, resolved } => (
            if *resolved {
                "ResolveReviewThread"
            } else {
                "UnresolveReviewThread"
            },
            json!({ "thread": thread }),
        ),
        PullRequestAction::Merge { method, head } => (
            "MergePullRequest",
            json!({
                "id": content,
                "method": match method {
                    MergeMethod::Merge => "MERGE",
                    MergeMethod::Squash => "SQUASH",
                    MergeMethod::Rebase => "REBASE",
                },
                "head": head,
            }),
        ),
        PullRequestAction::Close => ("ClosePullRequest", json!({ "id": content })),
        PullRequestAction::Reopen => ("ReopenPullRequest", json!({ "id": content })),
    })
}

// ponytail: GitHub applies the action at once, with no pending_mutation row and no retry.
// Queue it as an Intent when reviews must work offline.
pub async fn pull_request_action(
    client: &GithubClient,
    content: &ContentId,
    action: &PullRequestAction,
) -> Result<()> {
    let (name, variables) = operation(content, action)?;

    client
        .query::<IgnoredAny>(DOCUMENT, name, variables)
        .await?;

    Ok(())
}

/// The changed files with their diffs. GraphQL has no patch, so this reads the REST list.
// ponytail: the first 100 files only. Follow the `Link` header when larger pull requests matter.
pub async fn pull_request_patches(
    client: &GithubClient,
    repository: &str,
    number: u32,
) -> Result<Vec<PullRequestPatch>> {
    let (owner, name) = crate::repositories::repository_reference(repository)?;
    let files: Vec<wire::PullRequestPatch> = client
        .rest_get_content(&format!(
            "/repos/{owner}/{name}/pulls/{number}/files?per_page=100"
        ))
        .await?;

    Ok(files
        .into_iter()
        .map(|file| PullRequestPatch {
            path: file.filename,
            previous_path: file.previous_filename,
            additions: file.additions,
            deletions: file.deletions,
            patch: file.patch,
        })
        .collect())
}

fn reviewer(node: wire::Reviewer, state: ReviewerState) -> Option<PullRequestReviewer> {
    let kind = match node.kind.as_str() {
        "Team" => ReviewerKind::Team,
        "Bot" => ReviewerKind::Agent,
        _ => ReviewerKind::User,
    };

    Some(PullRequestReviewer {
        name: if kind == ReviewerKind::Team {
            node.name?
        } else {
            node.login?
        },
        avatar_url: node.avatar_url,
        kind,
        state,
    })
}

fn checks(rollup: wire::CheckRollup) -> PullRequestChecks {
    let mut checks = PullRequestChecks {
        state: match rollup.state.as_str() {
            "SUCCESS" => CheckState::Success,
            "FAILURE" | "ERROR" => CheckState::Failure,
            _ => CheckState::Pending,
        },
        passed: 0,
        failed: 0,
        pending: 0,
        skipped: 0,
    };

    for entry in rollup.contexts.into_iter().flat_map(|contexts| {
        contexts
            .check_run_counts_by_state
            .into_iter()
            .chain(contexts.status_context_counts_by_state)
            .flatten()
    }) {
        *match entry.state.as_str() {
            "SUCCESS" => &mut checks.passed,
            "SKIPPED" | "NEUTRAL" => &mut checks.skipped,
            "FAILURE" | "ERROR" | "CANCELLED" | "TIMED_OUT" | "ACTION_REQUIRED"
            | "STARTUP_FAILURE" | "STALE" => &mut checks.failed,
            _ => &mut checks.pending,
        } += entry.count;
    }

    checks
}

/// A test directory, or a `.test.`, `.spec.`, `.e2e.`, `_test.` or `test_` file name.
fn is_test(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let (directories, name) = path.rsplit_once('/').unwrap_or(("", &path));

    directories.split('/').any(|directory| {
        matches!(
            directory,
            "test" | "tests" | "__tests__" | "spec" | "specs" | "e2e" | "cypress"
        )
    }) || [".test.", ".spec.", ".e2e.", "_test.", "_spec."]
        .iter()
        .any(|marker| name.contains(marker))
        || name.starts_with("test_")
}

#[cfg(test)]
#[path = "pull_requests.test.rs"]
mod tests;
