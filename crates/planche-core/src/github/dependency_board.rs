use std::collections::HashSet;
use std::sync::Mutex;

use super::*;
use crate::github::ResponseError;
use crate::issue::dependencies::{
    DependencyBoard, DependencyBoardIssue, DependencyDirection, DependencyStatus,
};

const DOCUMENT: &str = include_str!("../../graphql/dependency_board.graphql");

pub async fn dependency_board(
    client: &GithubClient,
    account: &UserId,
    ids: Vec<ContentId>,
) -> Result<DependencyBoard> {
    let mut result = DependencyBoard {
        issues: Vec::new(),
        warning: None,
    };
    let mut seen = HashSet::new();
    let ids: Vec<_> = ids
        .into_iter()
        .filter(|id| !id.as_str().is_empty() && seen.insert(id.clone()))
        .collect();

    for batch in ids.chunks(20) {
        let affected = Mutex::new(HashSet::new());
        let reply = client
            .query_allow::<wire::DependencyReferencesData>(
                "DependencyBoard",
                DOCUMENT,
                json!({ "ids": batch }),
                |error| match access_error_index(error) {
                    Some(index) => {
                        affected
                            .lock()
                            .expect("partial issue response")
                            .insert(index);
                        true
                    }
                    None => false,
                },
            )
            .await;
        let data = match reply {
            Ok(reply) if reply.data.viewer.id == account.as_str() => reply.data,
            Ok(_) | Err(Error::Unauthorized) => return Err(Error::Unauthorized),
            Err(error) => {
                result.warning = Some(error.to_string());
                break;
            }
        };
        let affected = affected.into_inner().expect("partial issue response");

        for (index, (expected, node)) in batch.iter().zip(data.nodes).enumerate() {
            let Some(node) = node
                .filter(|node| node["__typename"] == "Issue" && node["id"] == expected.as_str())
            else {
                continue;
            };
            let classification = if node["state"] == "CLOSED" {
                DependencyStatus::Closed
            } else if !affected.contains(&index) {
                match serde_json::from_value::<wire::DependencyBoardIssue>(node) {
                    Ok(issue) => match classify(issue, |id, cursor| async move {
                        super::dependency_page(
                            client,
                            account,
                            &id,
                            DependencyDirection::BlockedBy,
                            Some(&cursor),
                        )
                        .await
                    })
                    .await
                    {
                        Ok(classification) => classification,
                        Err(Error::Unauthorized) => return Err(Error::Unauthorized),
                        Err(error) => {
                            result.warning.get_or_insert_with(|| error.to_string());
                            DependencyStatus::Unverified
                        }
                    },
                    Err(_) => DependencyStatus::Unverified,
                }
            } else {
                DependencyStatus::Unverified
            };
            result.issues.push(DependencyBoardIssue {
                id: expected.clone(),
                classification,
            });
        }
    }
    Ok(result)
}

fn access_error_index(error: &ResponseError) -> Option<usize> {
    if !matches!(error.error.kind.as_deref(), Some("NOT_FOUND" | "FORBIDDEN")) {
        return None;
    }
    let path = error.path.as_deref()?;
    if path.first()?.as_str()? != "nodes" {
        return None;
    }
    usize::try_from(path.get(1)?.as_u64()?).ok()
}

async fn classify<
    F: std::future::Future<Output = Result<crate::issue::dependencies::DependencyPage>>,
>(
    issue: wire::DependencyBoardIssue,
    mut fetch_next: impl FnMut(ContentId, String) -> F,
) -> Result<DependencyStatus> {
    let id = ContentId(issue.id);
    let page = issue.blocked_by;
    let mut total = issue
        .issue_dependencies_summary
        .total_blocked_by
        .max(page.total_count.unwrap_or(0));
    let supplied = page.nodes.len();
    let mut blockers = std::collections::HashMap::new();
    for blocker in page.nodes.into_iter().flatten() {
        blockers.insert(
            ContentId(blocker.id),
            matches!(blocker.state, wire::IssueState::Open),
        );
    }
    let mut complete = blockers.len() == supplied;
    let mut next = page
        .page_info
        .end_cursor
        .filter(|cursor| page.page_info.has_next_page && !cursor.is_empty());
    if page.page_info.has_next_page && next.is_none() {
        complete = false;
    }

    let mut cursors = HashSet::new();
    while let Some(cursor) = next.filter(|_| complete) {
        if !cursors.insert(cursor.clone()) {
            complete = false;
            break;
        }
        let page = fetch_next(id.clone(), cursor).await?;
        if total != page.total {
            complete = false;
        }
        total = total.max(page.total);
        complete &= !page.inaccessible;
        for entry in page.issues {
            complete &= blockers
                .insert(entry.issue.id, entry.state == IssueState::Open)
                .is_none();
        }
        next = page.next_cursor;
    }

    Ok(classification(
        matches!(issue.state, wire::IssueState::Closed),
        complete && blockers.len() == total as usize,
        blockers.values().filter(|&&open| open).count() as u32,
        issue.assignees.total_count,
    ))
}

fn classification(closed: bool, complete: bool, open: u32, assignees: u32) -> DependencyStatus {
    match (closed, complete, open, assignees) {
        (true, _, _, _) => DependencyStatus::Closed,
        (_, false, _, _) => DependencyStatus::Unverified,
        (_, _, 0, 0) => DependencyStatus::Available,
        (_, _, 0, assignees) => DependencyStatus::Assigned { assignees },
        (_, _, open_blockers, _) => DependencyStatus::Blocked { open_blockers },
    }
}

#[cfg(test)]
#[path = "dependency_board.test.rs"]
mod tests;
