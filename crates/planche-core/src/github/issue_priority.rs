use std::collections::HashMap;

use super::*;
use crate::issue::priority::{PriorityField, PrioritySource};

const DOCUMENT: &str = include_str!("../../graphql/issue_priority.graphql");

pub async fn organization_priority(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
) -> Result<Option<PrioritySource>> {
    load(account, client.can_write_issues(), content, |fields_after, values_after, fields, values| async move {
        Ok(client.query::<wire::IssueData>(DOCUMENT, "OrganizationIssuePriority", json!({
            "id": content, "fieldsAfter": fields_after, "valuesAfter": values_after, "fields": fields, "values": values
        })).await?.data)
    }).await
}

async fn load<F: std::future::Future<Output = Result<wire::IssueData>>>(
    account: &UserId,
    can_write: bool,
    content: &ContentId,
    mut fetch: impl FnMut(Option<String>, Option<String>, bool, bool) -> F,
) -> Result<Option<PrioritySource>> {
    let (mut fields_after, mut values_after) = (None, None);
    let (mut fields_active, mut values_active) = (true, true);
    let (mut field_cursors, mut value_cursors) = (HashSet::new(), HashSet::new());
    let mut owner = None;
    let mut fields = Vec::new();
    let mut values = HashMap::new();
    let mut can_update = can_write;

    while fields_active || values_active {
        let data = fetch(
            fields_after.take(),
            values_after.take(),
            fields_active,
            values_active,
        )
        .await?;
        if data.viewer.id != account.as_str() {
            return Err(Error::Unauthorized);
        }
        let Some(node) = data
            .node
            .filter(|node| node["__typename"] == "Issue" && node["id"] == content.as_str())
        else {
            return Ok(None);
        };
        let issue: wire::OrganizationPriorityNode =
            serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))?;
        let organization = issue.repository.owner;
        if organization.kind != "Organization" {
            return Ok(None);
        }
        if owner.as_ref().is_some_and(|(id, _)| id != &organization.id) {
            return Err(Error::IssuePriority(
                "The issue's organization changed. Refresh its priority fields.".into(),
            ));
        }
        owner = Some((organization.id, organization.login));
        can_update &= issue.viewer_can_update_metadata == Some(true);

        if fields_active {
            if let Some(page) = issue.repository.issue_fields {
                fields_after = activity_cursor(page.page_info, &mut field_cursors)?;
                fields.extend(page.nodes.into_iter().flatten().filter_map(|field| {
                    Some(PriorityField {
                        id: FieldId(field.id?),
                        name: field.name?,
                        options: field
                            .options?
                            .into_iter()
                            .map(|option| SelectOption {
                                id: OptionId(option.id),
                                name: option.name,
                                color: option.color,
                            })
                            .collect(),
                        selected: None,
                    })
                }));
            }
            fields_active = fields_after.is_some();
        }

        if values_active {
            if let Some(page) = issue.issue_field_values {
                values_after = activity_cursor(page.page_info, &mut value_cursors)?;
                values.extend(page.nodes.into_iter().flatten().filter_map(|value| {
                    Some((FieldId(value.field?.id), OptionId(value.option_id?)))
                }));
            }
            values_active = values_after.is_some();
        }
    }

    for field in &mut fields {
        field.selected = values
            .remove(&field.id)
            .filter(|id| field.options.iter().any(|option| &option.id == id));
    }

    Ok(owner.map(|(_, login)| PrioritySource {
        owner: login,
        can_update,
        pending: false,
        fields,
    }))
}

pub(super) async fn set(
    client: &GithubClient,
    content: &ContentId,
    field: &FieldId,
    to: Option<&OptionId>,
) -> Result<()> {
    let value = match to {
        Some(option) => json!({ "fieldId": field, "singleSelectOptionId": option }),
        None => json!({ "fieldId": field, "delete": true }),
    };
    let result = client
        .query::<wire::SetOrganizationPriorityData>(
            DOCUMENT,
            "SetOrganizationIssuePriority",
            json!({ "id": content, "field": value }),
        )
        .await?;
    if result
        .data
        .set_issue_field_value
        .and_then(|result| result.issue)
        .is_none_or(|issue| issue.id != content.as_str())
    {
        return Err(Error::Decode(
            "The issue-field mutation did not return the intended issue.".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "issue_priority.test.rs"]
mod tests;
