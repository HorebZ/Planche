use super::*;
use crate::issue::dependencies::DependencyCounts;

impl Cache {
    pub fn dependency_pending(&self, account: &UserId, content: &ContentId) -> Result<bool> {
        pending(&self.conn, account, content)
    }

    pub(crate) fn finish_dependency_change(
        &mut self,
        seq: i64,
        account: &UserId,
        counts: Vec<DependencyCounts>,
    ) -> Result<()> {
        let tx = self.write()?;
        let revision = Self::next_issue_revision(&tx)?;
        for counts in counts {
            tx.execute(
                "UPDATE issue SET content = json_set(content, '$.details',
                    json_set(COALESCE(json_extract(content, '$.details'), '{}'), '$.blocked_by', ?3, '$.blocking', ?4)),
                 revision = ?5
                 WHERE host = 'github.com' AND account_id = ?1 AND content_id = ?2 AND content IS NOT NULL",
                params![account.as_str(), counts.content.as_str(), counts.blocked_by, counts.blocking, revision],
            )?;
        }
        tx.execute("DELETE FROM pending_mutation WHERE seq = ?1", [seq])?;
        tx.commit()?;
        Ok(())
    }
}

pub(super) fn pending(conn: &Connection, account: &UserId, content: &ContentId) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pending_mutation WHERE account_id = ?1 AND project_id IS NULL
         AND status IN ('pending', 'in_flight') AND json_extract(intent, '$.type') = 'change_dependency'
         AND (content_id = ?2 OR json_extract(intent, '$.change.other') = ?2))",
        params![account.as_str(), content.as_str()], |row| row.get(0),
    )?)
}

#[cfg(test)]
#[path = "dependencies.test.rs"]
mod tests;
