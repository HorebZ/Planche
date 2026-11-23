use crate::description::access_denied;
use crate::domain::{ContentId, Label, UserId};
use crate::intent::Operation;
use crate::{Error, Result};

use super::Remote;

pub(crate) struct LabelEditResult {
    pub observed: Option<(bool, Vec<Label>)>,
    pub failure: Option<Error>,
}

async fn read(
    remote: &impl Remote,
    account: &UserId,
    content: &ContentId,
) -> Result<Option<(bool, Vec<Label>)>> {
    match remote.issue_labels(account, content).await {
        Err(error) if access_denied(&error) => Ok(None),
        result => result,
    }
}

pub(crate) async fn edit(
    remote: &impl Remote,
    account: &UserId,
    content: &ContentId,
    operations: Vec<Operation>,
    start: usize,
    mut remember: impl FnMut(usize) -> Result<()>,
) -> Result<LabelEditResult> {
    let mut observed = read(remote, account, content).await?;
    let mut failure = None;

    for (step, operation) in operations.into_iter().enumerate().skip(start) {
        let Some((true, current)) = &observed else {
            break;
        };
        let Operation::ChangeIssueLabels {
            content,
            add,
            mut labels,
        } = operation
        else {
            return Err(Error::Decode("unexpected operation in a label edit".into()));
        };
        labels.retain(|id| current.iter().any(|label| label.id.as_ref() == Some(id)) != add);
        if labels.is_empty() {
            remember(step + 1)?;
            continue;
        }

        remember(step)?;
        match remote
            .execute(&Operation::ChangeIssueLabels {
                content: content.clone(),
                add,
                labels,
            })
            .await
        {
            Ok(_) => remember(step + 1)?,
            Err(error) if error.is_transient() => return Err(error),
            Err(error) => {
                failure = Some(Error::IssueLabels(format!(
                    "GitHub refused the label change. Refresh the labels and check whether a label was removed. ({error})"
                )))
            }
        }

        observed = match read(remote, account, &content).await {
            Err(error) if failure.is_some() && error.is_transient() => break,
            result => result?,
        };
        if failure.is_some() {
            break;
        }
    }

    Ok(LabelEditResult { observed, failure })
}

#[cfg(test)]
#[path = "issue_labels.test.rs"]
mod tests;
