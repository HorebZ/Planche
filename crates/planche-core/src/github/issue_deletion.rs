use super::*;
use crate::issue::deletion::{IssueDeletionConfirmation, IssueDeletionProbe};

const DOCUMENT: &str = include_str!("../../graphql/issue_deletion.graphql");

pub async fn issue_deletion_target(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
    confirmation: &IssueDeletionConfirmation,
) -> Result<IssueDeletionProbe> {
    let data = client
        .query::<wire::IssueData>(DOCUMENT, "IssueDeletionTarget", json!({ "id": content }))
        .await?
        .data;
    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }
    let Some(node) = data.node.filter(|node| node["__typename"] == "Issue") else {
        return Err(Error::IssueDeletion(
            "This issue is unavailable on GitHub.".into(),
        ));
    };
    let issue: wire::IssueDeletionNode =
        serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))?;

    if issue.id != content.as_str()
        || issue.title != confirmation.title
        || issue.number != confirmation.number
        || issue.repository.name_with_owner != confirmation.repository
        || issue.repository.id.is_empty()
    {
        return Err(Error::IssueDeletion(
            "The issue changed. Refresh its details before confirming deletion again.".into(),
        ));
    }
    if !issue.viewer_can_delete || !issue.repository.has_issues_enabled {
        return Err(Error::Http(403));
    }

    Ok(IssueDeletionProbe {
        repository_id: issue.repository.id,
        repository_permission: issue.repository.viewer_permission,
    })
}

pub async fn delete_issue(
    client: &GithubClient,
    content: &ContentId,
    probe: &IssueDeletionProbe,
) -> Result<()> {
    let data = client
        .query::<wire::DeleteIssueData>(DOCUMENT, "DeleteIssue", json!({ "id": content }))
        .await?
        .data;

    if data.delete_issue.repository.id != probe.repository_id {
        return Err(Error::Decode(
            "issue deletion returned a different repository".into(),
        ));
    }

    Ok(())
}

pub async fn verify_issue_deletion(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
    number: u32,
    probe: &IssueDeletionProbe,
) -> Result<bool> {
    let data = client
        .query_with_missing::<wire::IssueDeletionVerificationData>(
            DOCUMENT,
            "VerifyIssueDeletion",
            json!({
                "repositoryId": probe.repository_id, "number": number, "issueId": content,
            }),
            &[&["node", "issue"], &["target"]],
        )
        .await?
        .data;

    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }
    let Some(node) = data.node.filter(|node| node["__typename"] == "Repository") else {
        return Err(unverified());
    };
    let repository: wire::IssueDeletionVerification =
        serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))?;

    if !data.target.is_null() {
        return if data.target["id"] == content.as_str() {
            Ok(false)
        } else {
            Err(unverified())
        };
    }

    verified_absent(repository, content, probe)
}

fn verified_absent(
    repository: wire::IssueDeletionVerification,
    content: &ContentId,
    probe: &IssueDeletionProbe,
) -> Result<bool> {
    if repository.id != probe.repository_id
        || !repository.has_issues_enabled
        || probe.repository_permission.is_none()
        || repository.viewer_permission != probe.repository_permission
    {
        return Err(unverified());
    }

    match repository.issue {
        serde_json::Value::Null => Ok(true),
        issue if issue["id"] == content.as_str() => Ok(false),
        _ => Err(unverified()),
    }
}

fn unverified() -> Error {
    Error::IssueDeletion("GitHub access changed. The deletion could not be verified.".into())
}

#[cfg(test)]
#[path = "issue_deletion.test.rs"]
mod tests;
