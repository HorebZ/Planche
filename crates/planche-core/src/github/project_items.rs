use super::*;
use crate::domain::{ProjectItemChoice, ProjectItemKind};

const DOCUMENT: &str = include_str!("../../graphql/project_items.graphql");

pub async fn find_project_items(
    client: &GithubClient,
    account: &UserId,
    repository: Option<&str>,
    query: &str,
) -> Result<Vec<ProjectItemChoice>> {
    let query = query.trim();
    if query.len() > 500 {
        return Err(Error::ProjectItem("Shorten the issue search.".into()));
    }
    let Some(repository) = repository else {
        let url = parse_issue_url(query, true)?;
        let data = client
            .query::<wire::ProjectItemByUrlData>(
                DOCUMENT,
                "ProjectItemByUrl",
                json!({ "url": url.as_str() }),
            )
            .await?
            .data;

        return choices(account, data.viewer, data.node, None);
    };

    let (owner, name) = crate::repositories::repository_reference(repository)?;
    let repository = format!("{owner}/{name}");
    if let Ok(number) = query.trim_start_matches('#').parse::<i32>()
        && number > 0
    {
        let data = client
            .query::<wire::ProjectItemByNumberData>(
                DOCUMENT,
                "ProjectItemByNumber",
                json!({ "owner": owner, "repository": name, "number": number }),
            )
            .await?
            .data;

        return choices(
            account,
            data.viewer,
            data.repository.and_then(|repo| repo.node),
            Some(&repository),
        );
    }

    let data = client
        .query::<wire::SearchProjectItemsData>(
            DOCUMENT,
            "SearchProjectItems",
            json!({
                "issues": format!("repo:{repository} is:issue {query}"),
                "pullRequests": format!("repo:{repository} is:pr {query}"),
            }),
        )
        .await?
        .data;

    choices(
        account,
        data.viewer,
        data.issues
            .nodes
            .into_iter()
            .chain(data.pull_requests.nodes)
            .flatten(),
        Some(&repository),
    )
}

fn choices(
    account: &UserId,
    viewer: wire::DescriptionViewer,
    nodes: impl IntoIterator<Item = serde_json::Value>,
    repository: Option<&str>,
) -> Result<Vec<ProjectItemChoice>> {
    if viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }
    let mut seen = HashSet::new();
    let mut items = Vec::new();

    for node in nodes {
        let (kind, path) = match node["__typename"].as_str() {
            Some("Issue") => (ProjectItemKind::Issue, "issues"),
            Some("PullRequest") => (ProjectItemKind::PullRequest, "pull"),
            _ => continue,
        };
        let entry: wire::RelatedIssueNode =
            serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))?;
        let repo = entry.repository.name_with_owner;
        crate::repositories::repository_reference(&repo)?;

        if entry.id.is_empty()
            || entry.number == 0
            || entry.url != format!("https://github.com/{repo}/{path}/{}", entry.number)
        {
            return Err(Error::Decode("invalid project item choice".into()));
        }
        if repository.is_none_or(|expected| expected.eq_ignore_ascii_case(&repo))
            && seen.insert(entry.id.clone())
        {
            items.push(ProjectItemChoice {
                id: ContentId(entry.id),
                kind,
                repository: repo,
                number: entry.number,
                title: entry.title,
                url: entry.url,
            });
        }
    }

    Ok(items)
}

pub(super) async fn link(
    client: &GithubClient,
    project: &ProjectId,
    content: &ContentId,
) -> Result<wire::LinkedProjectItem> {
    let data = client
        .query::<wire::LinkedProjectItemData>(
            DOCUMENT,
            "AddProjectItem",
            json!({ "projectId": project, "contentId": content }),
        )
        .await?
        .data;
    let item = data.add_project_v2_item_by_id.item;

    if item.id.is_empty() || item.project.id != project.as_str() {
        return Err(Error::Decode(
            "project addition returned a different item".into(),
        ));
    }

    Ok(item)
}

pub(super) async fn add(
    client: &GithubClient,
    project: &ProjectId,
    content: &ContentId,
) -> Result<ItemId> {
    let item = link(client, project, content).await?;
    let id = ItemId(item.id);

    if item.is_archived {
        client
            .query::<IgnoredAny>(
                MUTATIONS,
                "UnarchiveItem",
                json!({ "projectId": project, "itemId": id }),
            )
            .await?;
    }
    Ok(id)
}

pub(super) async fn remove(
    client: &GithubClient,
    project: &ProjectId,
    item: &ItemId,
) -> Result<()> {
    let data = client
        .query::<wire::RemovedProjectItemData>(
            DOCUMENT,
            "RemoveProjectItem",
            json!({ "projectId": project, "itemId": item }),
        )
        .await?
        .data;

    if data.delete_project_v2_item.deleted_item_id.as_deref() != Some(item.as_str()) {
        return Err(Error::Decode(
            "GitHub did not confirm the Project item removal".into(),
        ));
    }

    Ok(())
}
