use super::*;

const DOCUMENT: &str = include_str!("../../graphql/issue_labels.graphql");

pub async fn issue_labels(
    client: &GithubClient,
    account: &UserId,
    content: &ContentId,
    catalog: bool,
) -> Result<Option<(bool, Vec<Label>)>> {
    let mut labels = Vec::new();
    let mut after = None;
    let mut cursors = HashSet::new();

    loop {
        let data = client
            .query::<wire::IssueData>(
                DOCUMENT,
                "IssueLabels",
                json!({
                    "id": content, "after": after, "catalog": catalog,
                }),
            )
            .await?
            .data;
        if data.viewer.id != account.as_str() {
            return Err(Error::Unauthorized);
        }
        let Some(node) = data.node else {
            return Ok(None);
        };
        if node["__typename"] != "Issue" || node["id"] != content.as_str() {
            return Ok(None);
        }
        let node: wire::IssueLabelsNode =
            serde_json::from_value(node).map_err(|error| Error::Decode(error.to_string()))?;
        if catalog && !node.viewer_can_label {
            return Ok(Some((false, Vec::new())));
        }
        let page = if catalog {
            node.repository.and_then(|repo| repo.labels)
        } else {
            node.labels
        }
        .ok_or_else(|| Error::Decode("missing labels page".into()))?;
        after = activity_cursor(page.page_info, &mut cursors)?;
        for label in page.nodes.into_iter().flatten() {
            let id = label
                .id
                .filter(|id| !id.is_empty())
                .ok_or_else(|| Error::Decode("missing label ID".into()))?;
            if !labels
                .iter()
                .any(|saved: &Label| saved.id.as_ref() == Some(&id))
            {
                labels.push(Label {
                    id: Some(id),
                    name: label.name,
                    color: label.color,
                });
            }
        }
        if after.is_none() {
            return Ok(Some((node.viewer_can_label, labels)));
        }
    }
}

pub(super) async fn change(
    client: &GithubClient,
    content: &ContentId,
    add: bool,
    labels: &[String],
) -> Result<()> {
    let operation = if add {
        "AddIssueLabels"
    } else {
        "RemoveIssueLabels"
    };
    let reply = client
        .query::<wire::IssueLabelsMutationData>(
            DOCUMENT,
            operation,
            json!({ "id": content, "labels": labels }),
        )
        .await?;
    let result = if add {
        reply.data.add_labels_to_labelable
    } else {
        reply.data.remove_labels_from_labelable
    };
    if result
        .and_then(|result| result.labelable)
        .is_none_or(|issue| issue.id != content.as_str())
    {
        return Err(Error::Decode(
            "label mutation returned a different issue".into(),
        ));
    }
    Ok(())
}
