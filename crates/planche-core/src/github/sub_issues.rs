use super::*;
use crate::issue::sub_issues::{RelatedIssue, SubIssueCandidate, SubIssueChange, SubIssuePage};

const DOCUMENT: &str = include_str!("../../graphql/sub_issues.graphql");

pub async fn sub_issues(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
    after: Option<&str>,
) -> Result<SubIssuePage> {
    let data = client
        .query::<wire::IssueData>(
            DOCUMENT,
            "SubIssues",
            json!({ "id": content, "after": after }),
        )
        .await?
        .data;

    sub_issue_page(data, account, content, after, client.can_write_issues())
}

fn sub_issue_page(
    data: wire::IssueData,
    account: &UserId,
    content: &ContentId,
    after: Option<&str>,
    can_write: bool,
) -> Result<SubIssuePage> {
    let node = issue_node(data, account)?;
    if node["id"] != content.as_str() {
        return Err(Error::Decode(
            "sub-issue page does not match the requested issue".into(),
        ));
    }

    let page: wire::SubIssuePageNode = from_node(node)?;
    let children = page
        .sub_issues
        .nodes
        .into_iter()
        .flatten()
        .map(related)
        .collect::<Result<_>>()?;
    let next_cursor = if page.sub_issues.page_info.has_next_page {
        Some(
            page.sub_issues
                .page_info
                .end_cursor
                .filter(|cursor| !cursor.is_empty() && Some(cursor.as_str()) != after)
                .ok_or_else(|| Error::Decode("missing or repeated sub-issue cursor".into()))?,
        )
    } else {
        None
    };

    Ok(SubIssuePage {
        parent: page.parent.map(related).transpose()?,
        children,
        summary: page.sub_issues_summary,
        next_cursor,
        can_manage: can_write && page.viewer_can_update,
    })
}

pub async fn sub_issue_candidate(
    client: &GithubClient,
    account: &UserId,
    url: &str,
) -> Result<SubIssueCandidate> {
    let url = parse_issue_url(url, false)?;
    let data = client
        .query::<wire::IssueData>(
            DOCUMENT,
            "SubIssueCandidate",
            json!({ "url": url.as_str() }),
        )
        .await?
        .data;
    let node: wire::SubIssueCandidateNode = from_node(issue_node(data, account)?)?;

    Ok(SubIssueCandidate {
        issue: related(node.issue)?,
        parent: node.parent.map(related).transpose()?,
    })
}

async fn current_parent(client: &GithubClient, child: &ContentId) -> Result<Option<ContentId>> {
    let result = client
        .query::<wire::SubIssueParentData>(DOCUMENT, "SubIssueParent", json!({ "id": child }))
        .await?
        .data
        .node
        .ok_or_else(unavailable)?;

    if result.__typename != "Issue" || result.id != child.as_str() {
        return Err(unavailable());
    }

    Ok(result.parent.map(|parent| ContentId(parent.id)))
}

pub(super) async fn change(
    client: &GithubClient,
    parent: &ContentId,
    change: &SubIssueChange,
) -> Result<()> {
    change.validate(parent)?;

    match change {
        SubIssueChange::Attach {
            child,
            expected_parent,
        } => {
            let current = current_parent(client, child).await?;
            let Some(replace) = replacement(parent, current.as_ref(), expected_parent.as_ref())?
            else {
                return Ok(());
            };
            let result = client
                .query::<wire::AddSubIssueData>(
                    DOCUMENT,
                    "AddSubIssue",
                    json!({ "parent": parent, "child": child, "replace": replace }),
                )
                .await?
                .data
                .add_sub_issue;
            let confirmed = result.sub_issue.id == child.as_str()
                && result.issue.id == parent.as_str()
                && result
                    .sub_issue
                    .parent
                    .is_some_and(|value| value.id == parent.as_str());
            if !confirmed {
                return Err(unconfirmed());
            }
        }
        SubIssueChange::Detach { child } => {
            let result = client
                .query::<wire::RemoveSubIssueData>(
                    DOCUMENT,
                    "RemoveSubIssue",
                    json!({ "parent": parent, "child": child }),
                )
                .await?
                .data
                .remove_sub_issue;
            if result.issue.id != parent.as_str() || result.sub_issue.id != child.as_str() {
                return Err(unconfirmed());
            }
        }
        SubIssueChange::Move {
            child,
            anchor,
            before,
        } => {
            let result = client
                .query::<wire::ReorderSubIssueData>(
                    DOCUMENT,
                    "ReorderSubIssue",
                    json!({
                        "parent": parent, "child": child,
                        "before": before.then_some(anchor),
                        "after": (!before).then_some(anchor),
                    }),
                )
                .await?
                .data
                .reprioritize_sub_issue;
            if result.issue.id != parent.as_str() {
                return Err(unconfirmed());
            }
        }
    }

    Ok(())
}

fn replacement(
    parent: &ContentId,
    current: Option<&ContentId>,
    expected: Option<&ContentId>,
) -> Result<Option<bool>> {
    if current == Some(parent) {
        return Ok(None);
    }
    if current != expected {
        return Err(Error::SubIssue(
            "The sub-issue's parent changed. Check its current parent before retrying.".into(),
        ));
    }

    Ok(Some(expected.is_some()))
}

fn issue_node(data: wire::IssueData, account: &UserId) -> Result<serde_json::Value> {
    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }
    data.node
        .filter(|node| node["__typename"] == "Issue")
        .ok_or_else(unavailable)
}

fn from_node<T: serde::de::DeserializeOwned>(node: serde_json::Value) -> Result<T> {
    serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))
}

pub(super) fn related(issue: wire::RelatedIssueNode) -> Result<RelatedIssue> {
    let repository = issue.repository.name_with_owner;
    crate::repositories::repository_reference(&repository)?;
    if issue.id.is_empty()
        || issue.number == 0
        || issue.url != format!("https://github.com/{repository}/issues/{}", issue.number)
    {
        return Err(Error::Decode(
            "invalid related issue identity or URL".into(),
        ));
    }

    Ok(RelatedIssue {
        id: ContentId(issue.id),
        title: issue.title,
        number: issue.number,
        repository,
        url: issue.url,
    })
}

fn unavailable() -> Error {
    Error::SubIssue(
        "The issue or its relationships are unavailable with your GitHub access.".into(),
    )
}

fn unconfirmed() -> Error {
    Error::SubIssue(
        "GitHub did not confirm this change. Refresh the relationships before retrying.".into(),
    )
}

#[cfg(test)]
#[path = "sub_issues.test.rs"]
mod tests;
