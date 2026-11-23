use super::*;
use crate::issue::state::{IssueStateTarget, ObservedIssueState};

const DOCUMENT: &str = include_str!("../../graphql/issue_state.graphql");

pub async fn issue_state(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
) -> Result<ObservedIssueState> {
    let data = client
        .query::<wire::IssueData>(DOCUMENT, "IssueStateTarget", json!({ "id": content }))
        .await?
        .data;
    if data.viewer.id != account.as_str() {
        return Err(Error::Unauthorized);
    }
    let node: wire::IssueStateNode = serde_json::from_value(data.node.ok_or(Error::Http(404))?)
        .map_err(|error| Error::Decode(error.to_string()))?;
    if node.id != content.as_str() {
        return Err(Error::Decode("unexpected issue ID".into()));
    }

    Ok(ObservedIssueState {
        state: node.state,
        reason: node.state_reason,
        can_close: node.viewer_can_close,
        can_reopen: node.viewer_can_reopen,
        can_update: node.viewer_can_update,
    })
}

pub async fn set_issue_state(
    client: &GithubClient,
    content: &ContentId,
    target: IssueStateTarget,
    current: &ObservedIssueState,
) -> Result<()> {
    let (operation, variables) = match target.reason() {
        None if current.can_reopen => ("ReopenIssue", json!({ "id": content })),
        Some(reason) if current.state == IssueState::Open && current.can_close => {
            ("CloseIssue", json!({ "id": content, "reason": reason }))
        }
        Some(reason) if current.state == IssueState::Closed && current.can_update => (
            "UpdateIssueCloseReason",
            json!({ "id": content, "reason": reason }),
        ),
        _ => return Err(Error::Http(403)),
    };

    client
        .query::<IgnoredAny>(DOCUMENT, operation, variables)
        .await?;
    Ok(())
}

pub async fn mapped_project_status(
    client: &GithubClient,
    project: &ProjectId,
    item: &ItemId,
    field: &FieldId,
) -> Result<Option<OptionId>> {
    let mut after = None;
    loop {
        let data = client
            .query::<wire::MappedProjectStatusData>(
                DOCUMENT,
                "MappedProjectStatus",
                json!({ "id": item, "after": after }),
            )
            .await?
            .data;
        let node = data
            .node
            .filter(|node| node.project.id == project.as_str())
            .ok_or_else(|| Error::CardNotFound(item.to_string()))?;

        if let Some(value) = node.field_values.nodes.into_iter().flatten().find(|value| {
            value
                .field
                .as_ref()
                .is_some_and(|id| id.id == field.as_str())
        }) {
            return Ok(value.option_id.map(OptionId));
        }

        let page = node.field_values.page_info;
        if !page.has_next_page {
            return Ok(None);
        }
        after = Some(
            page.end_cursor
                .filter(|next| Some(next) != after.as_ref())
                .ok_or_else(|| Error::Decode("missing Project field cursor".into()))?,
        );
    }
}
