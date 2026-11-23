use super::*;
use crate::domain::RepositoryIssues;

impl Cache {
    pub fn issue_deletion_pending(&self, account: &UserId, content: &ContentId) -> Result<bool> {
        pending(&self.conn, account, content)
    }

    pub(crate) fn remember_issue_deletion(&self, mutation: &IssueMutation) -> Result<()> {
        let saved = self.conn.execute(
            "UPDATE pending_mutation SET intent = ?2 WHERE seq = ?1 AND status = 'in_flight'",
            params![
                mutation.seq,
                serde_json::to_string(&mutation.intent).expect("intent serializes")
            ],
        )?;
        if saved != 1 {
            return Err(Error::IssueDeletion(
                "The queued deletion is no longer current.".into(),
            ));
        }

        Ok(())
    }

    pub(crate) fn finish_issue_deletion(&mut self, content: &ContentId) -> Result<Vec<ItemId>> {
        let tx = self.write()?;
        let id = content.as_str();
        let items = tx
            .prepare_cached("SELECT id FROM item WHERE content_id = ?1 AND kind = 'ISSUE'")?
            .query_map([id], |row| row.get(0).map(ItemId))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        tx.execute(
            "INSERT OR IGNORE INTO deleted_issue (content_id) VALUES (?1)",
            [id],
        )?;
        tx.execute(
            "DELETE FROM pending_mutation WHERE content_id = ?1
             OR item_id IN (SELECT id FROM item WHERE content_id = ?1 AND kind = 'ISSUE')
             OR json_extract(intent, '$.content_id') = ?1
             OR json_extract(issue_state_work, '$.content') = ?1
             OR json_extract(intent, '$.card.id') = ?1
             OR json_extract(intent, '$.change.child') = ?1
             OR json_extract(intent, '$.change.other') = ?1
             OR json_extract(intent, '$.change.anchor') = ?1
             OR json_extract(intent, '$.action.parent_id') = ?1
             OR json_extract(intent, '$.action.issue.id') = ?1
             OR json_extract(publication_outcome, '$.issue.id') = ?1",
            [id],
        )?;
        tx.execute(
            "DELETE FROM item WHERE content_id = ?1 AND kind = 'ISSUE'",
            [id],
        )?;
        for table in ["issue", "issue_description", "issue_activity"] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE host = 'github.com' AND content_id = ?1"),
                [id],
            )?;
        }
        tx.execute("DELETE FROM issue_comment WHERE content_id = ?1", [id])?;
        tx.execute(
            "DELETE FROM issue_label_catalog WHERE content_id = ?1",
            [id],
        )?;
        let repository_pages = tx.prepare(
            "SELECT rowid, data FROM repository_issue_cache WHERE filter != 'options'
             AND EXISTS(SELECT 1 FROM json_each(data, '$.issues') WHERE json_extract(value, '$.id') = ?1)"
        )?.query_map([id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        for (row, data) in repository_pages {
            let mut data: RepositoryIssues =
                serde_json::from_str(&data).map_err(|error| Error::Cache(error.to_string()))?;
            data.issues
                .retain(|issue| !matches!(issue, ItemContent::Issue { id, .. } if id == content));
            data.group_columns();
            tx.execute(
                "UPDATE repository_issue_cache SET data = ?2 WHERE rowid = ?1",
                params![
                    row,
                    serde_json::to_string(&data).expect("repository issues serialize")
                ],
            )?;
        }

        tx.commit()?;

        Ok(items)
    }
}

pub(super) fn deleted_issue_ids(conn: &Connection) -> Result<std::collections::HashSet<ContentId>> {
    Ok(conn
        .prepare_cached("SELECT content_id FROM deleted_issue")?
        .query_map([], |row| row.get(0).map(ContentId))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn is_deleted(conn: &Connection, content: &ContentId) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM deleted_issue WHERE content_id = ?1)",
        [content.as_str()],
        |row| row.get(0),
    )?)
}

pub(super) fn pending(conn: &Connection, account: &UserId, content: &ContentId) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2
         AND project_id IS NULL AND status IN ('pending', 'in_flight')
         AND json_extract(intent, '$.type') = 'delete_issue')",
        params![account.as_str(), content.as_str()],
        |row| row.get(0),
    )?)
}

#[cfg(test)]
#[path = "deletion.test.rs"]
mod tests;
