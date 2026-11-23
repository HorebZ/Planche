use super::*;
use crate::issue::publication::{Publication, PublicationOutcome, PublicationReceipt};
use crate::repositories::repository_reference;

fn decode(value: &str) -> Result<IssueIntent> {
    serde_json::from_str(value).map_err(|error| Error::Cache(error.to_string()))
}

fn publication_row(
    conn: &Connection,
    account: &UserId,
    key: &ContentId,
) -> Result<Option<(i64, PublicationReceipt)>> {
    let row = conn
        .query_row(
            "SELECT seq, intent, publication_outcome FROM pending_mutation
         WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL
         AND json_extract(intent, '$.type') = 'publish' ORDER BY seq DESC LIMIT 1",
            params![account.as_str(), key.as_str()],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()?;

    row.map(|(seq, intent, outcome)| {
        let IssueIntent::Publish { action, .. } = decode(&intent)? else {
            return Err(Error::Cache("invalid issue publication".into()));
        };
        let outcome = outcome
            .map(|json| {
                serde_json::from_str(&json).map_err(|error| Error::Cache(error.to_string()))
            })
            .transpose()?;

        Ok((seq, PublicationReceipt { action, outcome }))
    })
    .transpose()
}

impl Cache {
    pub fn publication(
        &self,
        account: &UserId,
        key: &ContentId,
    ) -> Result<Option<PublicationReceipt>> {
        publication_row(&self.conn, account, key).map(|row| row.map(|(_, receipt)| receipt))
    }

    pub fn enqueue_publication(
        &mut self,
        account: &UserId,
        key: &ContentId,
        action: &Publication,
    ) -> Result<i64> {
        let reference = match action {
            Publication::Create {
                repository, title, ..
            } => {
                if title.trim().is_empty() {
                    return Err(Error::InvalidDraft("Enter an issue title.".into()));
                }
                repository
            }
            Publication::Convert {
                repository,
                project_id,
                item_id,
            } => {
                let board = self
                    .board(project_id, None)?
                    .ok_or_else(|| Error::CardNotFound(item_id.to_string()))?;

                if !board.columns.iter().flat_map(|column| &column.cards).any(|card| {
                    &card.item_id == item_id && !card.pending &&
                        matches!(&card.content, ItemContent::Draft { id, edit_error: None, .. } if !id.as_str().is_empty())
                }) {
                    return Err(Error::InvalidDraft("Sync pending changes to this draft before converting it.".into()));
                }
                repository
            }
            Publication::AddToProject { .. } => {
                return Err(Error::InvalidDraft(
                    "Create an issue before adding it to the project.".into(),
                ));
            }
        };
        repository_reference(reference)?;

        if let Some(project) = action.project()
            && self.meta(project)?.is_none_or(|meta| !meta.can_update)
        {
            return Err(Error::ReadOnlyProject);
        }

        let tx = self.write()?;
        let previous = publication_row(&tx, account, key)?;
        if let Some((seq, receipt)) = &previous
            && !matches!(receipt.outcome, Some(PublicationOutcome::Refused { .. }))
        {
            return Ok(*seq);
        }
        if let Publication::Convert {
            project_id,
            item_id,
            ..
        } = action
        {
            let pending = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pending_mutation WHERE project_account_id = ?1
                 AND project_id = ?2 AND item_id = ?3 AND status IN ('pending', 'in_flight', 'unknown'))",
                params![account.as_str(), project_id.as_str(), item_id.as_str()],
                |row| row.get::<_, bool>(0),
            )?;
            if pending {
                return Err(Error::InvalidDraft(
                    "Sync pending changes to this draft before converting it.".into(),
                ));
            }
        }
        if let Some((seq, _)) = previous {
            tx.execute("DELETE FROM pending_mutation WHERE seq = ?1", [seq])?;
        }
        let intent = IssueIntent::Publish {
            content_id: key.clone(),
            action: action.clone(),
        };
        tx.execute(
            &format!(
                "INSERT INTO pending_mutation (account_id, content_id, intent, created_at)
                       VALUES (?1, ?2, ?3, {NOW})"
            ),
            params![
                account.as_str(),
                key.as_str(),
                serde_json::to_string(&intent).expect("intent serializes")
            ],
        )?;
        let seq = tx.last_insert_rowid();
        tx.commit()?;

        Ok(seq)
    }

    pub fn add_publication(
        &self,
        account: &UserId,
        key: &ContentId,
        project: &ProjectId,
    ) -> Result<i64> {
        if self.meta(project)?.is_none_or(|meta| !meta.can_update) {
            return Err(Error::ReadOnlyProject);
        }
        let Some((seq, receipt)) = publication_row(&self.conn, account, key)? else {
            return Err(Error::InvalidDraft(
                "Create an issue before adding it to the project.".into(),
            ));
        };
        let issue = match receipt.outcome {
            Some(PublicationOutcome::Published {
                issue,
                added: false,
            }) => issue,
            Some(PublicationOutcome::AddFailed { issue, .. })
                if receipt.action.project() == Some(project) =>
            {
                issue
            }
            None if receipt.action.project() == Some(project) => return Ok(seq),
            _ => {
                return Err(Error::InvalidDraft(
                    "There is no issue to add to this project.".into(),
                ));
            }
        };
        let intent = IssueIntent::Publish {
            content_id: key.clone(),
            action: Publication::AddToProject {
                project_id: project.clone(),
                issue,
            },
        };
        self.conn.execute(
            "UPDATE pending_mutation SET status = 'pending', intent = ?2, publication_outcome = NULL
             WHERE seq = ?1 AND status = 'unknown'",
            params![seq, serde_json::to_string(&intent).expect("intent serializes")],
        )?;

        Ok(seq)
    }

    pub fn clear_publication(&self, account: &UserId, key: &ContentId) -> Result<()> {
        if let Some((seq, receipt)) = publication_row(&self.conn, account, key)?
            && receipt.outcome.is_some()
        {
            self.remove(seq)?;
        }

        Ok(())
    }

    pub(crate) fn finish_publication(&self, seq: i64, outcome: &PublicationOutcome) -> Result<()> {
        self.conn.execute(
            "UPDATE pending_mutation SET status = 'unknown', publication_outcome = ?2
             WHERE seq = ?1 AND status = 'in_flight'",
            params![
                seq,
                serde_json::to_string(outcome).expect("outcome serializes")
            ],
        )?;

        Ok(())
    }

    pub(super) fn reset_publications(&self, account: &UserId) -> Result<()> {
        let mut statement = self.conn.prepare_cached(
            "SELECT seq, intent FROM pending_mutation WHERE account_id = ?1 AND project_id IS NULL
             AND status = 'in_flight' AND json_extract(intent, '$.type') = 'publish'",
        )?;
        let rows = statement
            .query_map([account.as_str()], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        for (seq, intent) in rows {
            if let IssueIntent::Publish { action, .. } = decode(&intent)? {
                self.finish_publication(seq, &action.interrupted())?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
#[path = "publication.test.rs"]
mod tests;
