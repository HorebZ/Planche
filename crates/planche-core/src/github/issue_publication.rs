use super::*;
use crate::issue::publication::{Publication, PublicationOutcome, PublishedIssue};
use crate::repositories::repository_reference;

const DOCUMENT: &str = include_str!("../../graphql/issue_publication.graphql");

pub async fn publish_issue(
    client: &GithubClient,
    account: &UserId,
    action: &Publication,
    project: Option<&ProjectMeta>,
) -> PublicationOutcome {
    if let Publication::AddToProject { project_id, issue } = action {
        return match add_to_project(client, project, project_id, &issue.id).await {
            Ok(()) => PublicationOutcome::Published {
                issue: issue.clone(),
                added: true,
            },
            Err(error) => PublicationOutcome::AddFailed {
                issue: issue.clone(),
                message: error.to_string(),
            },
        };
    }

    match publish(client, account, action).await {
        Ok(issue) => PublicationOutcome::Published {
            issue,
            added: false,
        },
        Err(PublishError::Refused(error)) => PublicationOutcome::Refused {
            message: error.to_string(),
            github_url: None,
        },
        Err(PublishError::RequiresForm(github_url)) => PublicationOutcome::Refused {
            message: "This repository requires an issue form. Open GitHub to complete it.".into(),
            github_url: Some(github_url),
        },
        Err(PublishError::Uncertain) => action.interrupted(),
    }
}

enum PublishError {
    Refused(Error),
    RequiresForm(String),
    Uncertain,
}

impl From<Error> for PublishError {
    fn from(error: Error) -> Self {
        Self::Refused(error)
    }
}

async fn publish(
    client: &GithubClient,
    account: &UserId,
    action: &Publication,
) -> std::result::Result<PublishedIssue, PublishError> {
    let reference = match action {
        Publication::Create { repository, .. } | Publication::Convert { repository, .. } => {
            repository
        }
        Publication::AddToProject { .. } => unreachable!("project addition is handled separately"),
    };
    let (owner, name) = repository_reference(reference)?;
    let data = client
        .query::<wire::IssuePublicationRepositoryData>(
            DOCUMENT,
            "RepositoryIssuePublication",
            json!({ "owner": owner, "name": name }),
        )
        .await?
        .data;

    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized.into());
    }

    let repo = data.repository.ok_or(Error::Http(404))?;
    repository_reference(&repo.name_with_owner)?;
    if repo.id.is_empty() || !repo.has_issues_enabled || repo.is_archived || repo.is_disabled {
        return Err(Error::InvalidRepository(
            "Issues cannot be created in this repository.".into(),
        )
        .into());
    }
    if !repo.is_blank_issues_enabled {
        return Err(PublishError::RequiresForm(format!(
            "https://github.com/{}/issues/new/choose",
            repo.name_with_owner
        )));
    }

    let issue = match action {
        Publication::Create {
            title,
            body,
            parent_id,
            ..
        } => {
            let response = client
                .query::<wire::CreatedIssueData>(
                    DOCUMENT,
                    "CreateIssue",
                    json!({ "repositoryId": repo.id, "title": title.trim(), "body": body, "parentId": parent_id }),
                )
                .await
                .map_err(mutation_error)?;
            let issue = response.data.create_issue.issue;
            if let Some(parent) = parent_id
                && issue
                    .parent
                    .as_ref()
                    .is_none_or(|node| node.id != parent.as_str())
            {
                return Err(PublishError::Uncertain);
            }

            issue
        }
        Publication::Convert {
            project_id,
            item_id,
            ..
        } => {
            let item = client
                .query::<wire::DraftIssuePublicationData>(
                    DOCUMENT,
                    "DraftIssuePublication",
                    json!({ "itemId": item_id }),
                )
                .await?
                .data
                .node
                .ok_or(Error::Http(404))?;
            if item.id != item_id.as_str()
                || item.project.id != project_id.as_str()
                || item.is_archived
                || item
                    .content
                    .is_none_or(|content| content.__typename != "DraftIssue")
            {
                return Err(Error::InvalidDraft(
                    "This card is no longer an active project draft.".into(),
                )
                .into());
            }
            if !item.project.viewer_can_update {
                return Err(Error::ReadOnlyProject.into());
            }

            let response = client
                .query::<wire::ConvertedIssueData>(
                    DOCUMENT,
                    "ConvertDraftIssue",
                    json!({ "itemId": item_id, "repositoryId": repo.id }),
                )
                .await
                .map_err(mutation_error)?;
            let item = response
                .data
                .convert_project_v2_draft_issue_item_to_issue
                .item;

            if item.id != item_id.as_str() {
                return Err(PublishError::Uncertain);
            }

            item.content
        }
        Publication::AddToProject { .. } => unreachable!("project addition is handled separately"),
    };

    if issue.id.is_empty()
        || issue.number == 0
        || issue.url
            != format!(
                "https://github.com/{}/issues/{}",
                repo.name_with_owner, issue.number
            )
    {
        return Err(PublishError::Uncertain);
    }

    Ok(PublishedIssue {
        id: ContentId(issue.id),
        url: issue.url,
    })
}

fn mutation_error(error: Error) -> PublishError {
    match &error {
        Error::Unauthorized
        | Error::NotSignedIn
        | Error::OAuth(_)
        | Error::RateLimited { .. }
        | Error::Http(400 | 401 | 403 | 404 | 422 | 429) => PublishError::Refused(error),
        Error::GitHub(errors)
            if errors.iter().all(|error| {
                matches!(
                    error.kind.as_deref(),
                    Some("FORBIDDEN" | "NOT_FOUND" | "UNPROCESSABLE" | "VALIDATION_FAILED")
                )
            }) =>
        {
            PublishError::Refused(error)
        }
        _ => PublishError::Uncertain,
    }
}

async fn add_to_project(
    client: &GithubClient,
    project: Option<&ProjectMeta>,
    id: &ProjectId,
    issue: &ContentId,
) -> Result<()> {
    let project = project
        .filter(|project| &project.id == id && project.can_update)
        .ok_or(Error::ReadOnlyProject)?;
    let client = client
        .for_owner(&project.owner, Some(project.owner_is_org))
        .await?;
    let data = client
        .query::<wire::AddedIssueData>(
            DOCUMENT,
            "AddIssueToProject",
            json!({ "projectId": id, "issueId": issue }),
        )
        .await?
        .data;

    if data.add_project_v2_item_by_id.item.id.is_empty() {
        return Err(Error::Decode("project addition has no item ID".into()));
    }
    Ok(())
}
