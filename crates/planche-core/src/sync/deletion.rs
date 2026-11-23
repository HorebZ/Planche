use crate::domain::{ContentId, UserId};
use crate::issue::deletion::{IssueDeletionConfirmation, IssueDeletionProbe};
use crate::sync::Remote;
use crate::{Error, Result};

pub(crate) async fn delete_issue(
    remote: &impl Remote,
    account: &UserId,
    content: &ContentId,
    confirmation: &IssueDeletionConfirmation,
    probe: Option<&IssueDeletionProbe>,
    remember: impl FnOnce(&IssueDeletionProbe) -> Result<()>,
) -> Result<()> {
    let prepared;
    let probe = if let Some(probe) = probe {
        probe
    } else {
        prepared = remote
            .issue_deletion_target(account, content, confirmation)
            .await?;
        // After this point a restart can only verify the outcome with a read.
        remember(&prepared)?;

        match remote.delete_issue(content, &prepared).await {
            Ok(()) => return Ok(()),
            Err(error) if refused(&error) => return Err(error),
            Err(_) => &prepared,
        }
    };

    if remote
        .verify_issue_deletion(account, content, confirmation.number, probe)
        .await?
    {
        Ok(())
    } else {
        Err(Error::IssueDeletion(
            "GitHub still shows this issue. Confirm deletion again if needed.".into(),
        ))
    }
}

fn refused(error: &Error) -> bool {
    match error {
        Error::OAuth(_)
        | Error::NotSignedIn
        | Error::Unauthorized
        | Error::Http(400 | 401 | 403 | 422) => true,
        Error::GitHub(errors) => errors.iter().all(|error| {
            matches!(
                error.kind.as_deref(),
                Some("FORBIDDEN" | "UNPROCESSABLE" | "VALIDATION_FAILED")
            )
        }),
        _ => false,
    }
}

#[cfg(test)]
#[path = "deletion.test.rs"]
mod tests;
