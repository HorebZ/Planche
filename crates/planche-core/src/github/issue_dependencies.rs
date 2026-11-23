use super::*;
use crate::github::ResponseError;
use crate::issue::dependencies::{
    DependencyChange, DependencyCounts, DependencyDirection, DependencyIssue, DependencyPage,
};

const DOCUMENT: &str = include_str!("../../graphql/issue_dependencies.graphql");

pub async fn dependency_page(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
    direction: DependencyDirection,
    after: Option<&str>,
) -> Result<DependencyPage> {
    let incoming = direction == DependencyDirection::BlockedBy;
    let relation = if incoming { "blockedBy" } else { "blocking" };
    let reply = client
        .query_allow::<wire::IssueData>(
            "IssueDependencyPage",
            DOCUMENT,
            json!({ "id": content, "incoming": incoming, "after": after }),
            |entry| relation_error(entry, relation),
        )
        .await?;
    page(
        reply.data,
        account,
        content,
        direction,
        after,
        client.can_write_issues(),
        reply.partial,
    )
}

fn access_error(entry: &ResponseError) -> bool {
    matches!(entry.error.kind.as_deref(), Some("FORBIDDEN" | "NOT_FOUND"))
}

fn relation_error(entry: &ResponseError, relation: &str) -> bool {
    access_error(entry)
        && entry.path.as_ref().is_some_and(|path| {
            path.first().and_then(serde_json::Value::as_str) == Some("node")
                && path.get(1).and_then(serde_json::Value::as_str) == Some(relation)
        })
}

fn page(
    data: wire::IssueData,
    account: &UserId,
    content: &ContentId,
    direction: DependencyDirection,
    after: Option<&str>,
    can_write: bool,
    partial: bool,
) -> Result<DependencyPage> {
    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }
    let node = data
        .node
        .filter(|node| node["__typename"] == "Issue")
        .ok_or_else(unavailable)?;
    let issue: wire::DependencyPageNode =
        serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))?;
    if issue.id != content.as_str() {
        return Err(Error::Decode(
            "dependency page does not match the requested issue".into(),
        ));
    }

    let (total, connection, can_manage) = match direction {
        DependencyDirection::BlockedBy => (
            issue.issue_dependencies_summary.total_blocked_by,
            issue.blocked_by,
            can_write && issue.viewer_can_update_metadata == Some(true),
        ),
        DependencyDirection::Blocking => (
            issue.issue_dependencies_summary.total_blocking,
            issue.blocking,
            can_write,
        ),
    };
    let Some(connection) = connection else {
        return Ok(DependencyPage {
            issues: Vec::new(),
            total,
            inaccessible: true,
            next_cursor: None,
            can_manage: false,
        });
    };
    let next_cursor = if connection.page_info.has_next_page {
        Some(
            connection
                .page_info
                .end_cursor
                .filter(|cursor| !cursor.is_empty() && Some(cursor.as_str()) != after)
                .ok_or_else(|| Error::Decode("missing or repeated dependency cursor".into()))?,
        )
    } else {
        None
    };
    let total = total.max(connection.total_count.unwrap_or(0));
    let inaccessible = partial
        || connection.nodes.iter().any(Option::is_none)
        || (after.is_none() && next_cursor.is_none() && (connection.nodes.len() as u32) < total);
    let issues = connection
        .nodes
        .into_iter()
        .flatten()
        .map(|node| reference(node, can_write).map(|(issue, _)| issue))
        .collect::<Result<_>>()?;
    Ok(DependencyPage {
        issues,
        total,
        inaccessible,
        next_cursor,
        can_manage,
    })
}

type Reference = (DependencyIssue, Option<DependencyCounts>);

fn reference(node: wire::DependencyIssueNode, can_write: bool) -> Result<Reference> {
    let issue = super::sub_issues::related(node.reference)?;
    let counts = node
        .issue_dependencies_summary
        .map(|summary| DependencyCounts {
            content: issue.id.clone(),
            blocked_by: summary.blocked_by,
            blocking: summary.blocking,
        });
    Ok((
        DependencyIssue {
            issue,
            can_manage: can_write && node.viewer_can_update_metadata == Some(true),
            state: match node.state {
                wire::IssueState::Open => IssueState::Open,
                wire::IssueState::Closed => IssueState::Closed,
            },
        },
        counts,
    ))
}

async fn references(
    client: &GithubClient,
    account: &UserId,
    ids: &[ContentId],
) -> Result<Vec<Reference>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let reply = client
        .query_allow::<wire::DependencyReferencesData>(
            "IssueDependencyReferences",
            DOCUMENT,
            json!({ "ids": ids }),
            |entry| {
                access_error(entry)
                    && entry.path.as_ref().is_some_and(|path| {
                        path.first().and_then(serde_json::Value::as_str) == Some("nodes")
                            && path.get(1).and_then(serde_json::Value::as_u64).is_some()
                    })
            },
        )
        .await?;

    if reply.data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }
    reply
        .data
        .nodes
        .into_iter()
        .flatten()
        .filter(|node| {
            node["__typename"] == "Issue" && ids.iter().any(|id| node["id"] == id.as_str())
        })
        .map(|node| {
            let node =
                serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))?;
            reference(node, client.can_write_issues())
        })
        .collect()
}

pub async fn find_dependencies(
    client: &GithubClient,
    account: &UserId,
    repository: Option<&str>,
    query: &str,
) -> Result<Vec<DependencyIssue>> {
    let ids = super::find_project_items(client, account, repository, query)
        .await?
        .into_iter()
        .filter(|item| item.kind == crate::domain::ProjectItemKind::Issue)
        .map(|item| item.id)
        .collect::<Vec<_>>();
    Ok(references(client, account, &ids)
        .await?
        .into_iter()
        .map(|(issue, _)| issue)
        .collect())
}

async fn presence(
    client: &GithubClient,
    account: &UserId,
    dependent: &ContentId,
    blocker: &ContentId,
) -> Result<Option<bool>> {
    let mut after = None;
    let mut seen = HashSet::new();
    let mut cursors = HashSet::new();
    let mut incomplete = false;
    let mut total = 0;
    loop {
        let page = dependency_page(
            client,
            account,
            dependent,
            DependencyDirection::BlockedBy,
            after.as_deref(),
        )
        .await?;
        if !page.can_manage {
            return Err(Error::Http(403));
        }
        incomplete |= page.inaccessible;
        total = total.max(page.total);
        for issue in page.issues {
            if &issue.issue.id == blocker {
                return Ok(Some(true));
            }
            seen.insert(issue.issue.id);
        }
        let Some(next) = page.next_cursor else {
            return Ok((!incomplete && seen.len() >= total as usize).then_some(false));
        };
        if !cursors.insert(next.clone()) {
            return Err(Error::Decode("repeated dependency cursor".into()));
        }
        after = Some(next);
    }
}

pub async fn change(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
    change: &DependencyChange,
) -> Result<Vec<DependencyCounts>> {
    let (dependent, blocker) = change.endpoints(content)?;
    let ids = [dependent.clone(), blocker.clone()];
    let pair = references(client, account, &ids).await?;
    if !ids
        .iter()
        .all(|id| pair.iter().any(|(issue, _)| &issue.issue.id == id))
    {
        return Err(unavailable());
    }
    if !pair
        .iter()
        .any(|(issue, _)| &issue.issue.id == dependent && issue.can_manage)
    {
        return Err(Error::Http(403));
    }

    if presence(client, account, dependent, blocker).await? == Some(change.add) {
        return Ok(pair.into_iter().filter_map(|(_, counts)| counts).collect());
    }
    let operation = if change.add {
        "AddIssueDependency"
    } else {
        "RemoveIssueDependency"
    };
    let result = client
        .query::<wire::DependencyMutationData>(
            DOCUMENT,
            operation,
            json!({ "dependent": dependent, "blocker": blocker }),
        )
        .await
        .and_then(|reply| {
            let payload = if change.add {
                reply.data.add_blocked_by
            } else {
                reply.data.remove_blocked_by
            };
            receipt(payload, dependent, blocker)
        });

    match result {
        Ok(counts) => Ok(counts),
        Err(error) if error.is_transient() => Err(error),
        Err(error) => {
            if presence(client, account, dependent, blocker)
                .await
                .ok()
                .flatten()
                == Some(change.add)
            {
                Ok(references(client, account, &ids)
                    .await?
                    .into_iter()
                    .filter_map(|(_, counts)| counts)
                    .collect())
            } else {
                Err(error)
            }
        }
    }
}

fn receipt(
    payload: Option<wire::DependencyMutation>,
    dependent: &ContentId,
    blocker: &ContentId,
) -> Result<Vec<DependencyCounts>> {
    let confirmed = payload
        .and_then(|payload| Some((payload.issue?, payload.blocking_issue?)))
        .filter(|(issue, blocking)| {
            issue.id == dependent.as_str() && blocking.id == blocker.as_str()
        })
        .ok_or_else(|| {
            Error::IssueDependency("GitHub did not confirm this dependency change.".into())
        })?;
    Ok([confirmed.0, confirmed.1]
        .map(|issue| DependencyCounts {
            content: ContentId(issue.id),
            blocked_by: issue.issue_dependencies_summary.blocked_by,
            blocking: issue.issue_dependencies_summary.blocking,
        })
        .into())
}

fn unavailable() -> Error {
    Error::IssueDependency(
        "The issue or its dependencies are unavailable with your GitHub access.".into(),
    )
}

#[cfg(test)]
#[path = "issue_dependencies.test.rs"]
mod tests;
