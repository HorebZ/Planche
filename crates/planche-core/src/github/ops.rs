//! One function per GraphQL operation. Converts wire types into `domain` types.

use serde::de::IgnoredAny;
use serde_json::json;
use std::collections::HashSet;

use super::{GithubClient, decode, wire};
use crate::domain::{
    ActivityEntry, ActivityKind, CardDetails, ClosingPullRequest, ContentId, Field, FieldId, Issue,
    IssueActivity, IssuePermissions, IssueState, Item, ItemContent, ItemId, Label,
    LinkedPullRequest, OptionId, OwnerProjects, ProjectId, ProjectList, ProjectMeta,
    ProjectSummary, PullRequestState, SelectOption, User, UserId, View, ViewId, ViewLayout, Viewer,
};
use crate::error::{Error, Result};
use crate::intent::Operation;

const QUERIES: &str = include_str!("../../graphql/queries.graphql");
const MUTATIONS: &str = include_str!("../../graphql/mutations.graphql");

#[path = "comments.rs"]
mod comments;
pub use comments::{find_comment, post_comment};

#[path = "repository_issues.rs"]
mod repository_issues;
pub use repository_issues::{repository_issue_options, repository_issues};

#[path = "repositories.rs"]
mod repositories;
pub use repositories::{repository_by_id, repository_by_reference, repository_catalog};

#[path = "issue_publication.rs"]
mod issue_publication;
pub use issue_publication::publish_issue;

#[path = "sub_issues.rs"]
mod sub_issues;
pub use sub_issues::{sub_issue_candidate, sub_issues};

#[path = "project_items.rs"]
mod project_items;
pub use project_items::find_project_items;

#[path = "pull_requests.rs"]
mod pull_requests;
pub use pull_requests::{
    pull_request_action, pull_request_detail, pull_request_patches, pull_requests,
};

#[path = "issue_deletion.rs"]
mod issue_deletion;
pub use issue_deletion::{delete_issue, issue_deletion_target, verify_issue_deletion};

pub async fn issue_activity(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
) -> Result<Option<IssueActivity>> {
    load_activity(account, content, |timeline_after, prs_after, timeline, prs| async move {
        Ok(client.query::<wire::ActivityData>(
            include_str!("../../graphql/issue_activity.graphql"),
            "IssueActivity",
            json!({ "id": content, "timelineAfter": timeline_after, "pullRequestsAfter": prs_after, "timeline": timeline, "pullRequests": prs }),
        ).await?.data)
    }).await
}

async fn load_activity<F: std::future::Future<Output = Result<wire::ActivityData>>>(
    account: &UserId,
    content: &ContentId,
    mut fetch: impl FnMut(Option<String>, Option<String>, bool, bool) -> F,
) -> Result<Option<IssueActivity>> {
    let mut activity = IssueActivity {
        entries: vec![],
        pull_requests: vec![],
        fetched_at: String::new(),
    };
    let (mut timeline_after, mut prs_after) = (None, None);
    let (mut timeline, mut prs) = (true, true);
    let (mut entry_ids, mut pr_ids) = (HashSet::new(), HashSet::new());
    let (mut timeline_cursors, mut pr_cursors) = (HashSet::new(), HashSet::new());

    while timeline || prs {
        let data = fetch(timeline_after, prs_after, timeline, prs).await?;

        if data.viewer.id != account.as_str() {
            return Err(Error::Unauthorized);
        }

        let Some(node) = data.node else {
            return Ok(None);
        };

        if node["__typename"] != "Issue" || node["id"] != content.as_str() {
            return Err(Error::Decode(
                "activity issue identity does not match the request".into(),
            ));
        }

        let node: wire::ActivityNode =
            serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))?;
        timeline_after = None;
        prs_after = None;

        if activity.entries.is_empty() {
            activity.entries.push(ActivityEntry {
                id: content.as_str().into(),
                kind: ActivityKind::Created,
                author: node.author.and_then(|author| author.login),
                created_at: node.created_at,
                body: None,
                subject: None,
            });
        }

        if timeline {
            let page = node
                .timeline_items
                .ok_or_else(|| Error::Decode("missing activity page".into()))?;

            timeline_after = activity_cursor(page.page_info, &mut timeline_cursors)?;
            activity.entries.extend(
                page.nodes
                    .into_iter()
                    .flatten()
                    .filter(|entry| entry_ids.insert(entry.id.clone()))
                    .map(|entry| ActivityEntry {
                        id: entry.id,
                        kind: match entry.kind {
                            wire::ActivityKind::IssueComment => ActivityKind::Comment,
                            wire::ActivityKind::CommentDeletedEvent => ActivityKind::CommentDeleted,
                            wire::ActivityKind::ClosedEvent => ActivityKind::Closed,
                            wire::ActivityKind::ReopenedEvent => ActivityKind::Reopened,
                            wire::ActivityKind::AssignedEvent => ActivityKind::Assigned,
                            wire::ActivityKind::UnassignedEvent => ActivityKind::Unassigned,
                            wire::ActivityKind::LabeledEvent => ActivityKind::Labeled,
                            wire::ActivityKind::UnlabeledEvent => ActivityKind::Unlabeled,
                        },
                        author: entry.author.or(entry.actor).and_then(|author| author.login),
                        created_at: entry.created_at,
                        body: entry.body.filter(|_| !entry.is_minimized),
                        subject: entry
                            .assignee
                            .and_then(|assignee| assignee.login)
                            .or_else(|| entry.label.map(|label| label.name)),
                    }),
            );
        }

        if prs {
            let page = node
                .closed_by_pull_requests_references
                .ok_or_else(|| Error::Decode("missing closing pull requests page".into()))?;

            prs_after = activity_cursor(page.page_info, &mut pr_cursors)?;
            activity.pull_requests.extend(
                page.nodes
                    .into_iter()
                    .flatten()
                    .filter(|pr| pr_ids.insert(pr.id.clone()))
                    .map(|pr| ClosingPullRequest {
                        id: pr.id,
                        repo: pr.repository.name_with_owner,
                        number: pr.number,
                        title: pr.title,
                        url: pr.url,
                        state: pr_state(pr.state),
                        is_draft: pr.is_draft,
                    }),
            );
        }

        timeline = timeline_after.is_some();
        prs = prs_after.is_some();
    }

    Ok(Some(activity))
}

fn activity_cursor(info: wire::PageInfo, seen: &mut HashSet<String>) -> Result<Option<String>> {
    if !info.has_next_page {
        return Ok(None);
    }

    let cursor = info
        .end_cursor
        .filter(|cursor| !cursor.is_empty() && seen.insert(cursor.clone()))
        .ok_or_else(|| Error::Decode("missing or repeated activity pagination cursor".into()))?;

    Ok(Some(cursor))
}

pub async fn issue_reference(
    client: &GithubClient,
    account: &UserId,
    url: &str,
) -> Result<Option<ContentId>> {
    let url = parse_issue_url(url, false)?;
    let data = client
        .query::<wire::IssueData>(
            include_str!("../../graphql/issue_reference.graphql"),
            "IssueReference",
            json!({ "url": url.as_str() }),
        )
        .await?
        .data;

    reference_from_wire(data, account)
}

fn parse_issue_url(url: &str, allow_pull_request: bool) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(url).map_err(|error| Error::Decode(error.to_string()))?;
    let segments: Vec<_> = url.path().trim_matches('/').split('/').collect();
    if url.scheme() != "https"
        || url.host_str() != Some("github.com")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || segments.len() != 4
        || !(segments[2] == "issues" || (allow_pull_request && segments[2] == "pull"))
        || segments[3]
            .parse::<u64>()
            .ok()
            .is_none_or(|number| number == 0)
    {
        return Err(Error::Decode("invalid GitHub issue URL".into()));
    }
    crate::repositories::repository_reference(&format!("{}/{}", segments[0], segments[1]))?;

    Ok(url)
}

fn reference_from_wire(data: wire::IssueData, account: &UserId) -> Result<Option<ContentId>> {
    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }

    let Some(node) = data.node.filter(|node| node["__typename"] == "Issue") else {
        return Ok(None);
    };
    let id = node["id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| Error::Decode("missing issue identity".into()))?;

    Ok(Some(ContentId(id.into())))
}

/// Loaded on demand, never as an additional query in the Project sync loop.
pub async fn issue(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
) -> Result<Option<(Issue, String)>> {
    let mut loaded = load_issue(account, content, |assignees_after, labels_after| async move {
        Ok(client.query::<wire::IssueData>(
            include_str!("../../graphql/issue.graphql"),
            "Issue",
            json!({ "id": content, "assigneesAfter": assignees_after, "labelsAfter": labels_after }),
        ).await?.data)
    }).await?;
    if let Some((issue, _)) = &mut loaded {
        complete_draft_status(client, account, &mut issue.content).await?;
    }
    if !client.can_write_issues()
        && let Some((issue, _)) = &mut loaded
    {
        issue.permissions = Some(IssuePermissions {
            comment: false,
            assign: false,
            close: false,
            reopen: false,
            label: false,
            update: false,
            delete: false,
        });
    }

    Ok(loaded)
}

async fn complete_draft_status(
    client: &GithubClient,
    account: &UserId,
    content: &mut ItemContent,
) -> Result<()> {
    if let ItemContent::Issue { id, details, .. } = content
        && details.pull_request_count > 100
        && !details.has_draft_pull_request
    {
        let activity = issue_activity(client, account, id)
            .await?
            .ok_or_else(|| Error::Decode("linked pull requests are no longer available".into()))?;
        details.has_draft_pull_request = activity.pull_requests.iter().any(|pr| pr.is_draft);
    }

    Ok(())
}

async fn load_issue<F: std::future::Future<Output = Result<wire::IssueData>>>(
    account: &UserId,
    content: &ContentId,
    mut fetch: impl FnMut(Option<String>, Option<String>) -> F,
) -> Result<Option<(Issue, String)>> {
    let mut assignees_after = None;
    let mut labels_after = None;
    let mut assignees_done = false;
    let mut labels_done = false;
    let mut result: Option<(Issue, String)> = None;

    loop {
        let data = fetch(assignees_after, labels_after).await?;
        let Some(mut node) = issue_from_wire(data, account, content)? else {
            return Ok(None);
        };
        let wire::Content::Issue {
            assignees, labels, ..
        } = &mut node.content
        else {
            return Ok(None);
        };
        let cursor = |info: Option<wire::PageInfo>| -> Result<Option<String>> {
            let info = info.ok_or_else(|| Error::Decode("missing issue pageInfo".into()))?;

            if info.has_next_page && info.end_cursor.is_none() {
                return Err(Error::Decode("missing issue pagination cursor".into()));
            }

            Ok(next_cursor(info))
        };
        let next_assignees = cursor(assignees.page_info.take())?.filter(|_| !assignees_done);
        let next_labels = cursor(labels.page_info.take())?.filter(|_| !labels_done);
        let page_content = content_from_wire(node.content);

        if let Some((issue, _)) = &mut result {
            let ItemContent::Issue {
                assignees: saved_users,
                labels: saved_labels,
                ..
            } = &mut issue.content
            else {
                unreachable!("issue validated on the first page");
            };

            if let ItemContent::Issue {
                assignees, labels, ..
            } = page_content
            {
                if !assignees_done {
                    saved_users.extend(assignees);
                }

                if !labels_done {
                    saved_labels.extend(labels);
                }
            }
        } else {
            result = Some((
                Issue {
                    content: page_content,
                    complete: true,
                    permissions: Some(IssuePermissions {
                        comment: !node.locked
                            && node.viewer_can_react
                            && !node.comment_repository.is_archived
                            && !node.comment_repository.is_disabled,
                        assign: node.viewer_can_assign,
                        close: node.viewer_can_close,
                        reopen: node.viewer_can_reopen,
                        label: node.viewer_can_label,
                        update: node.viewer_can_update,
                        delete: node.viewer_can_delete,
                    }),
                    fetched_at: String::new(),
                },
                node.body,
            ));
        }

        assignees_after = next_assignees;
        labels_after = next_labels;
        assignees_done = assignees_after.is_none();
        labels_done = labels_after.is_none();

        if assignees_after.is_none() && labels_after.is_none() {
            return Ok(result);
        }
    }
}

fn issue_from_wire(
    data: wire::IssueData,
    account: &UserId,
    content: &ContentId,
) -> Result<Option<wire::IssueNode>> {
    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }

    let Some(node) = data
        .node
        .filter(|node| node["__typename"] == "Issue" && node["id"] == content.as_str())
    else {
        return Ok(None);
    };

    serde_json::from_value(node)
        .map(Some)
        .map_err(|error| Error::Decode(error.to_string()))
}

pub async fn issue_description(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
) -> Result<Option<String>> {
    let reply = client
        .query::<wire::IssueDescriptionData>(
            include_str!("../../graphql/issue_description.graphql"),
            "IssueDescription",
            json!({ "id": content.as_str() }),
        )
        .await?;

    description_from_wire(reply.data, account, content)
}

fn description_from_wire(
    data: wire::IssueDescriptionData,
    account: &UserId,
    content: &ContentId,
) -> Result<Option<String>> {
    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }

    Ok(data
        .node
        .filter(|node| node.id == content.as_str() && node.__typename == "Issue")
        .and_then(|node| node.body))
}

/// The signed-in user, and the token scopes from `x-oauth-scopes`.
pub async fn viewer(client: &GithubClient) -> Result<(Viewer, Option<String>)> {
    let reply = client
        .query::<wire::ViewerData>(QUERIES, "Viewer", json!({}))
        .await?;
    let v = reply.data.viewer;
    let viewer = Viewer {
        id: UserId(v.id),
        login: v.login,
        name: v.name,
        avatar_url: v.avatar_url,
    };

    Ok((viewer, reply.scopes))
}

/// Active installed organizations for GitHub Apps; viewer memberships for legacy tokens.
///
/// Uses REST `/user/orgs`: GraphQL `viewer.organizations` leaves out some memberships
/// that REST returns, and their projects would silently disappear.
pub async fn viewer_organizations(client: &GithubClient) -> Result<Vec<String>> {
    const PER_PAGE: usize = 100;

    if client.uses_app_permissions() {
        return app_organizations(client).await;
    }

    let mut logins = Vec::new();

    for page in 1.. {
        let orgs: Vec<wire::Organization> = client
            .rest_get(&format!("/user/orgs?per_page={PER_PAGE}&page={page}"))
            .await?;
        let last = orgs.len() < PER_PAGE;

        logins.extend(orgs.into_iter().map(|o| o.login));

        if last {
            break;
        }
    }

    Ok(logins)
}

async fn app_organizations(client: &GithubClient) -> Result<Vec<String>> {
    let mut logins = Vec::new();

    for page in 1.. {
        let reply: wire::UserInstallations = client
            .rest_get(&format!("/user/installations?per_page=100&page={page}"))
            .await?;
        let last = reply.installations.len() < 100;

        logins.extend(installation_organizations(reply));

        if last {
            break;
        }
    }

    logins.sort_by_key(|login| login.to_lowercase());
    logins.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

    Ok(logins)
}

fn installation_organizations(reply: wire::UserInstallations) -> Vec<String> {
    reply
        .installations
        .into_iter()
        .filter(|installation| {
            installation.account.kind == "Organization" && installation.suspended_at.is_none()
        })
        .map(|installation| installation.account.login)
        .collect()
}

/// Organization projects, plus the viewer's projects for legacy tokens. An organization that
/// refuses the token goes into `sso_blocked` instead of failing the list.
pub async fn list_projects(client: &GithubClient) -> Result<ProjectList> {
    let (viewer, _) = viewer(client).await?;
    let organization_client = client.organization_client()?;
    let organization_client = if client.restricted_oauth() {
        organization_client.as_ref()
    } else {
        Some(client)
    };
    let mut orgs = match organization_client {
        Some(client) => viewer_organizations(client).await?,
        None => Vec::new(),
    };

    orgs.sort_by_key(|login| login.to_lowercase());

    let mut owners = Vec::new();

    // GitHub App project permissions cover organizations, not private user-owned projects.
    if !client.uses_app_permissions() {
        owners.push(OwnerProjects {
            projects: owner_projects(client, &viewer.login, false).await?,
            login: viewer.login,
            is_org: false,
        });
    }
    let mut sso_blocked = Vec::new();

    for login in orgs {
        match owner_projects(
            organization_client.ok_or(Error::Unauthorized)?,
            &login,
            true,
        )
        .await
        {
            Ok(projects) => owners.push(OwnerProjects {
                login,
                is_org: true,
                projects,
            }),
            Err(Error::GitHub(errors)) if errors.iter().any(|e| e.is_access_denied()) => {
                sso_blocked.push(login)
            }
            Err(error) => return Err(error),
        }
    }

    Ok(ProjectList {
        owners,
        sso_blocked,
    })
}

async fn owner_projects(
    client: &GithubClient,
    login: &str,
    is_org: bool,
) -> Result<Vec<ProjectSummary>> {
    let mut projects = Vec::new();
    let mut after: Option<String> = None;

    loop {
        let reply = client
            .query::<wire::ListProjectsData>(
                QUERIES,
                "ListProjects",
                json!({ "login": login, "isOrg": is_org, "after": after }),
            )
            .await?;

        let Some(owner) = reply.data.user.or(reply.data.organization) else {
            return Ok(projects);
        };

        let page = owner.projects_v2;

        projects.extend(page.nodes.into_iter().flatten().map(|p| ProjectSummary {
            id: ProjectId(p.id),
            number: p.number,
            title: p.title,
            closed: p.closed,
            url: p.url,
        }));

        match next_cursor(page.page_info) {
            Some(cursor) => after = Some(cursor),
            None => return Ok(projects),
        }
    }
}

pub async fn project_meta(client: &GithubClient, project: &ProjectId) -> Result<ProjectMeta> {
    let reply = client
        .query::<wire::ProjectMetaData>(QUERIES, "ProjectMeta", json!({ "projectId": project }))
        .await?;

    meta_from_wire(project_node(reply.data.node)?)
}

/// Fetches the metadata and the first 100 items of `<owner>/<number>`, where `@me` is the
/// viewer, in one request. `items_page` follows `next_cursor`.
pub async fn board_page(
    client: &GithubClient,
    owner: &str,
    number: u32,
) -> Result<(ProjectMeta, ItemsPage)> {
    let not_found = || Error::ProjectNotFound {
        owner: owner.to_owned(),
        number,
    };
    let reply = client
        .query::<wire::ProjectBoardData>(
            QUERIES,
            "ProjectBoard",
            json!({ "login": owner, "viewer": owner == "@me", "number": number }),
        )
        .await
        .map_err(|e| match e {
            Error::GitHub(errors)
                if errors
                    .iter()
                    .any(|e| e.kind.as_deref() == Some("NOT_FOUND")) =>
            {
                not_found()
            }
            e => e,
        })?;
    let project = reply
        .data
        .viewer
        .or(reply.data.repository_owner)
        .and_then(|o| o.project_v2)
        .ok_or_else(not_found)?;

    let mut page = items_page_from_wire(project.items);

    page.account = Some(UserId(reply.data.account.id));

    Ok((meta_from_wire(project.meta)?, page))
}

/// The 100 items after `cursor`.
pub async fn items_page(
    client: &GithubClient,
    project: &ProjectId,
    cursor: &str,
) -> Result<ItemsPage> {
    let reply = client
        .query::<wire::ProjectItemsData>(
            QUERIES,
            "ProjectItems",
            json!({ "projectId": project, "after": cursor }),
        )
        .await?;

    Ok(items_page_from_wire(project_node(reply.data.node)?.items))
}

/// Sends one mutation. `AddDraftIssue` answers with the new item's ID.
#[path = "issue_state.rs"]
mod issue_state;
pub use issue_state::{issue_state, mapped_project_status, set_issue_state};

#[path = "dependency_board.rs"]
mod dependency_board;
#[path = "issue_dependencies.rs"]
mod issue_dependencies;
pub use dependency_board::dependency_board;
#[path = "issue_labels.rs"]
mod issue_labels;
#[path = "issue_priority.rs"]
mod issue_priority;
pub use issue_dependencies::{change as change_dependency, dependency_page, find_dependencies};
pub use issue_labels::issue_labels;
pub use issue_priority::organization_priority;

pub async fn execute(client: &GithubClient, operation: &Operation) -> Result<Option<ItemId>> {
    let (name, variables) = match operation {
        Operation::ChangeIssueDependency { .. } => {
            return Err(Error::Decode(
                "dependency writes require an authenticated issue pair".into(),
            ));
        }
        Operation::SetOrganizationPriority { content, field, to } => {
            issue_priority::set(client, content, field, to.as_ref()).await?;
            return Ok(None);
        }
        Operation::ChangeIssueLabels {
            content,
            add,
            labels,
        } => {
            issue_labels::change(client, content, *add, labels).await?;
            return Ok(None);
        }
        Operation::SetIssueState { .. } | Operation::DeleteIssue { .. } => {
            return Err(Error::Decode("issue deletion requires verification".into()));
        }
        Operation::AddExistingItem {
            project_id,
            content_id,
        } => {
            return project_items::add(client, project_id, content_id)
                .await
                .map(Some);
        }
        Operation::RemoveProjectItem {
            project_id,
            item_id,
        } => {
            project_items::remove(client, project_id, item_id).await?;

            return Ok(None);
        }
        Operation::ChangeSubIssue { parent, change } => {
            sub_issues::change(client, parent, change).await?;

            return Ok(None);
        }
        Operation::PublishIssue { .. } => {
            return Err(Error::Decode("issue publication requires a receipt".into()));
        }
        Operation::UpdateIssueBody { content_id, body } => {
            ("UpdateIssueBody", json!({ "id": content_id, "body": body }))
        }
        Operation::AddComment {
            content_id,
            request_id,
            body,
        } => {
            post_comment(client, content_id, request_id, body).await?;

            return Ok(None);
        }
        Operation::SetSingleSelect {
            project_id,
            item_id,
            field_id,
            option_id,
        } => (
            "SetSingleSelect",
            json!({ "projectId": project_id, "itemId": item_id, "fieldId": field_id, "optionId": option_id }),
        ),
        Operation::ClearFieldValue {
            project_id,
            item_id,
            field_id,
        } => (
            "ClearFieldValue",
            json!({ "projectId": project_id, "itemId": item_id, "fieldId": field_id }),
        ),
        Operation::MoveItemPosition {
            project_id,
            item_id,
            after_id,
        } => (
            "MoveItemPosition",
            json!({ "projectId": project_id, "itemId": item_id, "afterId": after_id }),
        ),
        Operation::ArchiveItem {
            project_id,
            item_id,
        } => (
            "ArchiveItem",
            json!({ "projectId": project_id, "itemId": item_id }),
        ),
        Operation::UnarchiveItem {
            project_id,
            item_id,
        } => (
            "UnarchiveItem",
            json!({ "projectId": project_id, "itemId": item_id }),
        ),
        Operation::AddDraftIssue { project_id, title } => {
            let reply = client
                .query::<wire::AddDraftIssueData>(
                    MUTATIONS,
                    "AddDraftIssue",
                    json!({ "projectId": project_id, "title": title }),
                )
                .await?;

            return Ok(Some(ItemId(
                reply.data.add_project_v2_draft_issue.project_item.id,
            )));
        }
        Operation::AddAssignees {
            assignable_id,
            assignee_ids,
        } => (
            "AddAssignees",
            json!({ "assignableId": assignable_id, "assigneeIds": assignee_ids }),
        ),
        Operation::RemoveAssignees {
            assignable_id,
            assignee_ids,
        } => (
            "RemoveAssignees",
            json!({ "assignableId": assignable_id, "assigneeIds": assignee_ids }),
        ),
        Operation::SetDraftAssignees {
            draft_issue_id,
            assignee_ids,
        } => (
            "SetDraftAssignees",
            json!({ "draftIssueId": draft_issue_id, "assigneeIds": assignee_ids }),
        ),
        Operation::UpdateDraft {
            draft_issue_id,
            title,
            body,
        } => {
            let mut input = json!({ "draftIssueId": draft_issue_id });

            if let Some(title) = title {
                input["title"] = json!(title);
            }
            if let Some(body) = body {
                input["body"] = json!(body);
            }

            ("UpdateDraft", json!({ "input": input }))
        }
    };

    client
        .query::<IgnoredAny>(MUTATIONS, name, variables)
        .await?;

    Ok(None)
}

/// The first 100 users who can be assigned in `owner/name`.
pub async fn assignable_users(client: &GithubClient, owner: &str, name: &str) -> Result<Vec<User>> {
    let reply = client
        .query::<wire::AssignableUsersData>(
            QUERIES,
            "AssignableUsers",
            json!({ "owner": owner, "name": name }),
        )
        .await?;
    let repository = reply
        .data
        .repository
        .ok_or_else(|| Error::Decode(format!("repository {owner}/{name} is null")))?;

    Ok(users(repository.assignable_users))
}

/// Decodes a captured `ProjectMeta` response body.
pub fn decode_project_meta(body: &str) -> Result<ProjectMeta> {
    let (data, _) = decode::<wire::ProjectMetaData>(body)?;

    meta_from_wire(project_node(data.node)?)
}

pub struct ItemsPage {
    /// Authenticated viewer of a ProjectBoard response; following pages share its client.
    pub account: Option<UserId>,
    pub items: Vec<Item>,
    pub next_cursor: Option<String>,
    /// Items in the whole project, archived ones included.
    pub total_count: u32,
}

/// Decodes a captured `ProjectItems` response body.
pub fn decode_project_items(body: &str) -> Result<ItemsPage> {
    let (data, _) = decode::<wire::ProjectItemsData>(body)?;

    Ok(items_page_from_wire(project_node(data.node)?.items))
}

fn project_node<T>(node: Option<T>) -> Result<T> {
    node.ok_or_else(|| Error::Decode("project node is null".into()))
}

fn next_cursor(page_info: wire::PageInfo) -> Option<String> {
    page_info.end_cursor.filter(|_| page_info.has_next_page)
}

fn meta_from_wire(p: wire::Project) -> Result<ProjectMeta> {
    Ok(ProjectMeta {
        id: ProjectId(p.id),
        number: p.number,
        title: p.title,
        url: p.url,
        owner_is_org: p.owner.typename == "Organization",
        can_update: p.viewer_can_update,
        owner: p.owner.login,
        updated_at: p.updated_at,
        fields: p
            .fields
            .nodes
            .into_iter()
            .flatten()
            .map(|f| Field {
                is_issue_field: f.is_issue_field,
                id: FieldId(f.id),
                name: f.name,
                data_type: f.data_type,
                options: f.options.map(|options| {
                    options
                        .into_iter()
                        .map(|o| SelectOption {
                            id: OptionId(o.id),
                            name: o.name,
                            color: o.color,
                        })
                        .collect()
                }),
            })
            .collect(),
        views: p
            .views
            .nodes
            .into_iter()
            .flatten()
            .filter_map(|v| {
                let layout = match v.layout.as_str() {
                    "BOARD_LAYOUT" => ViewLayout::Board,
                    "TABLE_LAYOUT" => ViewLayout::Table,
                    "ROADMAP_LAYOUT" => ViewLayout::Roadmap,
                    _ => return None,
                };

                Some(View {
                    id: ViewId(v.id),
                    number: v.number,
                    name: v.name,
                    layout,
                    filter: v.filter,
                    manual_order: v.sort_by_fields.total_count == 0,
                    group_by: v
                        .vertical_group_by_fields
                        .nodes
                        .into_iter()
                        .flatten()
                        .find_map(|f| f.id)
                        .map(FieldId),
                })
            })
            .collect(),
    })
}

fn items_page_from_wire(page: wire::Connection<wire::Item>) -> ItemsPage {
    ItemsPage {
        account: None,
        total_count: page.total_count.unwrap_or_default(),
        items: page
            .nodes
            .into_iter()
            .flatten()
            .map(item_from_wire)
            .collect(),
        next_cursor: next_cursor(page.page_info),
    }
}

fn item_from_wire(item: wire::Item) -> Item {
    let single_selects = item
        .field_values
        .nodes
        .into_iter()
        .flatten()
        .filter_map(|value| match value {
            wire::FieldValue::SingleSelect {
                option_id: Some(option),
                field: wire::FieldRef { id: Some(field) },
            } => Some((FieldId(field), OptionId(option))),
            _ => None,
        })
        .collect();

    Item {
        id: crate::domain::ItemId(item.id),
        archived: item.is_archived,
        updated_at: item.updated_at,
        single_selects,
        content: item
            .content
            .map_or(ItemContent::Redacted, content_from_wire),
    }
}

fn content_from_wire(content: wire::Content) -> ItemContent {
    match content {
        wire::Content::DraftIssue {
            id,
            title,
            body,
            assignees,
        } => ItemContent::Draft {
            id: ContentId(id),
            title,
            body,
            assignees: users(assignees),
            edit_error: None,
        },
        wire::Content::Issue {
            id,
            number,
            title,
            url,
            issue_state,
            repository,
            assignees,
            labels,
            created_at,
            updated_at,
            author,
            comments,
            parent,
            sub_issues_summary,
            issue_dependencies_summary,
            closed_by_pull_requests_references,
        } => ItemContent::Issue {
            id: ContentId(id),
            number,
            title,
            url,
            repo: repository.name_with_owner,
            state: match issue_state {
                wire::IssueState::Open => IssueState::Open,
                wire::IssueState::Closed => IssueState::Closed,
            },
            assignees: users(assignees),
            labels: labels_from_wire(labels),
            details: Box::new(CardDetails {
                created_at,
                updated_at,
                author: author.map(|author| crate::domain::Author {
                    login: author.login,
                    avatar_url: author.avatar_url,
                }),
                comment_count: comments.map(|comments| comments.total_count),
                parent_title: parent.map(|p| p.title),
                sub_issues: sub_issues_summary.filter(|s| s.total > 0),
                blocked_by: issue_dependencies_summary
                    .as_ref()
                    .map_or(0, |d| d.blocked_by),
                blocking: issue_dependencies_summary
                    .as_ref()
                    .map_or(0, |d| d.blocking),
                pull_request_count: closed_by_pull_requests_references
                    .as_ref()
                    .map_or(0, |p| p.total_count),
                has_draft_pull_request: closed_by_pull_requests_references
                    .as_ref()
                    .is_some_and(|prs| prs.nodes.iter().flatten().any(|pr| pr.is_draft)),
                pull_request: closed_by_pull_requests_references
                    .filter(|p| p.total_count == 1)
                    .and_then(|p| p.nodes.into_iter().flatten().next())
                    .map(|p| LinkedPullRequest {
                        number: p.number,
                        title: p.title,
                        state: pr_state(p.pr_state),
                        is_draft: p.is_draft,
                    }),
            }),
        },
        wire::Content::PullRequest {
            id,
            number,
            title,
            url,
            pr_state,
            is_draft,
            repository,
            assignees,
            labels,
            created_at,
            updated_at,
            author,
            comments,
        } => ItemContent::PullRequest {
            id: ContentId(id),
            number,
            title,
            url,
            repo: repository.name_with_owner,
            state: self::pr_state(pr_state),
            is_draft,
            assignees: users(assignees),
            labels: labels_from_wire(labels),
            details: Box::new(CardDetails {
                created_at,
                updated_at,
                author: author.map(|author| crate::domain::Author {
                    login: author.login,
                    avatar_url: author.avatar_url,
                }),
                comment_count: comments.map(|comments| comments.total_count),
                ..Default::default()
            }),
        },
    }
}

fn pr_state(state: wire::PullRequestState) -> PullRequestState {
    match state {
        wire::PullRequestState::Open => PullRequestState::Open,
        wire::PullRequestState::Closed => PullRequestState::Closed,
        wire::PullRequestState::Merged => PullRequestState::Merged,
    }
}

fn users(nodes: wire::Nodes<wire::User>) -> Vec<User> {
    nodes
        .nodes
        .into_iter()
        .flatten()
        .map(|u| User {
            id: UserId(u.id),
            login: u.login,
            avatar_url: u.avatar_url,
        })
        .collect()
}

fn labels_from_wire(nodes: wire::Nodes<wire::Label>) -> Vec<Label> {
    nodes
        .nodes
        .into_iter()
        .flatten()
        .map(|l| Label {
            id: l.id,
            name: l.name,
            color: l.color,
        })
        .collect()
}

#[cfg(test)]
#[path = "ops.test.rs"]
mod tests;
