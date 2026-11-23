use super::*;
use crate::issue::labels::{CachedIssueLabels, IssueLabelCatalog};
use std::collections::HashSet;

impl Cache {
    pub fn cached_issue_labels(
        &self,
        account: &UserId,
        content: &ContentId,
    ) -> Result<CachedIssueLabels> {
        let json: Option<String> = self.conn.query_row(
            "SELECT catalog.labels FROM issue_label_catalog catalog JOIN issue
             ON issue.host = 'github.com' AND issue.account_id = catalog.account_id AND issue.content_id = catalog.content_id
             WHERE catalog.account_id = ?1 AND catalog.content_id = ?2 AND json_extract(issue.permissions, '$.label') = 1 AND issue.content IS NOT NULL",
            params![account.as_str(), content.as_str()], |row| row.get(0),
        ).optional()?.flatten();
        let catalog = json
            .map(|json| {
                serde_json::from_str(&json).map_err(|error| Error::Cache(error.to_string()))
            })
            .transpose()?;
        let pending = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2
               AND project_id IS NULL AND status IN ('pending', 'in_flight') AND json_extract(intent, '$.type') = 'edit_labels')",
            params![account.as_str(), content.as_str()], |row| row.get(0),
        )?;
        Ok(CachedIssueLabels { catalog, pending })
    }

    pub(crate) fn begin_issue_label_catalog(
        &mut self,
        account: &UserId,
        content: &ContentId,
    ) -> Result<i64> {
        let tx = self.write()?;
        let revision = Self::next_issue_revision(&tx)?;
        tx.execute(
            "INSERT INTO issue_label_catalog (account_id, content_id, revision) VALUES (?1, ?2, ?3)
             ON CONFLICT (account_id, content_id) DO UPDATE SET revision = excluded.revision",
            params![account.as_str(), content.as_str(), revision],
        )?;
        tx.commit()?;
        Ok(revision)
    }

    pub(crate) fn finish_issue_label_catalog(
        &mut self,
        account: &UserId,
        content: &ContentId,
        revision: i64,
        result: Option<(bool, Vec<Label>)>,
    ) -> Result<IssueLabelCatalog> {
        let current: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM issue_label_catalog WHERE account_id = ?1 AND content_id = ?2 AND revision = ?3)",
            params![account.as_str(), content.as_str(), revision], |row| row.get(0),
        )?;
        if !current {
            return Ok(
                match self.issue(crate::description::HOST, account, content)? {
                    Some(issue)
                        if issue
                            .permissions
                            .as_ref()
                            .is_some_and(|permissions| permissions.label) =>
                    {
                        self.cached_issue_labels(account, content)?
                            .catalog
                            .map_or(IssueLabelCatalog::ReadOnly, |labels| {
                                IssueLabelCatalog::Ready { labels }
                            })
                    }
                    Some(_) => IssueLabelCatalog::ReadOnly,
                    None => IssueLabelCatalog::Unavailable,
                },
            );
        }
        match result {
            Some((true, labels)) => {
                let changed = self.conn.execute(
                    "UPDATE issue_label_catalog SET labels = ?4 WHERE account_id = ?1 AND content_id = ?2 AND revision = ?3
                     AND EXISTS (SELECT 1 FROM issue WHERE host = 'github.com' AND account_id = ?1 AND content_id = ?2
                                 AND content IS NOT NULL AND json_extract(permissions, '$.label') = 1)",
                    params![account.as_str(), content.as_str(), revision, serde_json::to_string(&labels).expect("labels serialize")],
                )?;
                Ok(if changed == 1 {
                    IssueLabelCatalog::Ready { labels }
                } else {
                    IssueLabelCatalog::ReadOnly
                })
            }
            Some((false, _)) => {
                self.label_access_lost(account, content)?;
                Ok(IssueLabelCatalog::ReadOnly)
            }
            None => {
                self.invalidate_issue(crate::description::HOST, account, content)?;
                Ok(IssueLabelCatalog::Unavailable)
            }
        }
    }

    pub(crate) fn validate_label_edit(
        &self,
        account: &UserId,
        content: &ContentId,
        current: &[Label],
        add: &[Label],
        remove: &[String],
    ) -> Result<()> {
        let saved = self.cached_issue_labels(account, content)?;
        if saved.pending {
            return Err(Error::IssueLabels(
                "Wait for the queued label changes to finish.".into(),
            ));
        }
        if add.is_empty() && remove.is_empty() {
            return Err(Error::IssueLabels(
                "Choose at least one label change.".into(),
            ));
        }
        let catalog = saved.catalog.unwrap_or_default();
        let mut seen = HashSet::new();
        if !add.iter().all(|label| {
            label
                .id
                .as_ref()
                .is_some_and(|id| !id.is_empty() && catalog.contains(label) && seen.insert(id))
        }) || !remove.iter().all(|id| {
            !id.is_empty()
                && current.iter().any(|label| label.id.as_ref() == Some(id))
                && seen.insert(id)
        }) {
            return Err(Error::IssueLabels(
                "Refresh the issue and choose its repository's current labels.".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn label_access_lost(
        &mut self,
        account: &UserId,
        content: &ContentId,
    ) -> Result<()> {
        let tx = self.write()?;
        let revision = Self::next_issue_revision(&tx)?;
        tx.execute("UPDATE issue SET permissions = json_set(permissions, '$.label', json('false')), revision = ?3
                    WHERE host = 'github.com' AND account_id = ?1 AND content_id = ?2 AND permissions IS NOT NULL",
            params![account.as_str(), content.as_str(), revision])?;
        clear(&tx, account, content)?;
        tx.execute("DELETE FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL
                    AND json_extract(intent, '$.type') = 'edit_labels'", params![account.as_str(), content.as_str()])?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn label_step(&self, seq: i64) -> Result<usize> {
        Ok(self.conn.query_row(
            "SELECT labels_step FROM pending_mutation WHERE seq = ?1",
            [seq],
            |row| row.get::<_, u32>(0),
        )? as usize)
    }

    pub(crate) fn remember_label_step(&self, seq: i64, step: usize) -> Result<()> {
        let saved = self.conn.execute(
            "UPDATE pending_mutation SET labels_step = ?2 WHERE seq = ?1 AND status = 'in_flight'",
            params![seq, step as u32],
        )?;
        if saved != 1 {
            return Err(Error::IssueLabels(
                "This issue is no longer available for labeling.".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn finish_label_edit(
        &mut self,
        seq: i64,
        account: &UserId,
        content: &ContentId,
        labels: &[Label],
    ) -> Result<()> {
        let tx = self.write()?;
        let revision = Self::next_issue_revision(&tx)?;
        tx.execute(
            &format!("UPDATE issue SET content = json_set(content, '$.labels', json(?3)), labels_verified_at = {NOW}, revision = ?4
             WHERE host = 'github.com' AND account_id = ?1 AND content_id = ?2 AND content IS NOT NULL"),
            params![account.as_str(), content.as_str(), serde_json::to_string(labels).expect("labels serialize"), revision],
        )?;
        tx.execute("DELETE FROM pending_mutation WHERE seq = ?1", [seq])?;
        tx.commit()?;
        Ok(())
    }
}

pub(super) fn clear(conn: &Connection, account: &UserId, content: &ContentId) -> Result<()> {
    conn.execute(
        "DELETE FROM issue_label_catalog WHERE account_id = ?1 AND content_id = ?2",
        params![account.as_str(), content.as_str()],
    )?;
    Ok(())
}
