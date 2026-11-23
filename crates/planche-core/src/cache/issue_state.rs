use super::*;
use crate::issue::state::{IssueStatusMapping, ObservedIssueState, StateWork};

fn key(account: &UserId, project: &ProjectId) -> String {
    format!("issue_status_mapping:{account}:{project}")
}

fn valid(meta: &ProjectMeta, mapping: &IssueStatusMapping) -> bool {
    meta.fields.iter().any(|field| {
        field.id == mapping.field_id
            && field
                .options
                .as_ref()
                .is_some_and(|options| options.iter().any(|option| option.id == mapping.option_id))
    })
}

pub(super) fn mappings(
    conn: &Connection,
    account: &UserId,
    meta: &ProjectMeta,
) -> Result<Vec<IssueStatusMapping>> {
    let stored: Option<String> = conn
        .query_row(
            "SELECT value FROM kv WHERE key = ?1",
            [key(account, &meta.id)],
            |row| row.get(0),
        )
        .optional()?;
    let mut entries: Vec<IssueStatusMapping> = stored
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|error| Error::Cache(error.to_string()))?
        .unwrap_or_default();
    entries.retain(|mapping| valid(meta, mapping));
    Ok(entries)
}

pub(super) fn prune_mappings(
    conn: &Connection,
    account: &UserId,
    meta: &ProjectMeta,
) -> Result<()> {
    let key = key(account, &meta.id);
    let entries = mappings(conn, account, meta)?;
    conn.execute(
        "UPDATE kv SET value = ?2 WHERE key = ?1",
        params![
            key,
            serde_json::to_string(&entries).expect("mappings serialize")
        ],
    )?;
    Ok(())
}

impl Cache {
    pub fn issue_status_mappings(
        &mut self,
        account: &UserId,
        project: &ProjectId,
        change: Option<Vec<IssueStatusMapping>>,
    ) -> Result<Vec<IssueStatusMapping>> {
        let meta = self.meta(project)?.ok_or(Error::ReadOnlyProject)?;
        let tx = self.write()?;
        let active: Option<String> = tx
            .query_row("SELECT value FROM kv WHERE key = 'account_id'", [], |row| {
                row.get(0)
            })
            .optional()?;
        if active.as_deref() != Some(account.as_str()) {
            return Err(Error::NotSignedIn);
        }
        if let Some(entries) = change {
            if !meta.can_update {
                return Err(Error::ReadOnlyProject);
            }
            let mut seen = std::collections::HashSet::new();
            if !entries.iter().all(|mapping| {
                valid(&meta, mapping) && seen.insert((&mapping.field_id, &mapping.option_id))
            }) {
                return Err(Error::IssueState(
                    "Refresh the Project and choose existing options.".into(),
                ));
            }
            set_kv(
                &tx,
                &key(account, project),
                &serde_json::to_string(&entries).expect("mappings serialize"),
            )?;
        }
        let result = mappings(&tx, account, &meta)?;
        tx.commit()?;
        Ok(result)
    }

    pub(super) fn mapped_issue_move(
        &self,
        account: &UserId,
        project: &ProjectId,
        item: &ItemId,
        field: &FieldId,
        option: &OptionId,
    ) -> Result<Option<StateWork>> {
        let Some(meta) = self.meta(project)? else {
            return Ok(None);
        };
        let Some(mapping) = mappings(&self.conn, account, &meta)?
            .into_iter()
            .find(|mapping| &mapping.field_id == field && &mapping.option_id == option)
        else {
            return Ok(None);
        };

        let Some(card) = self
            .items(project)?
            .into_iter()
            .find(|card| &card.id == item)
        else {
            return Ok(None);
        };
        let current = card.option_for(field);
        // Reordering within the same option is independent of the issue's state.
        if current == Some(option) {
            return Ok(None);
        }
        Ok(match card.content {
            ItemContent::Issue { id, state, .. } => Some(StateWork::new(id, mapping.target, state)),
            _ => None,
        })
    }

    pub(crate) fn state_work(&self, seq: i64) -> Result<Option<StateWork>> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT issue_state_work FROM pending_mutation WHERE seq = ?1",
                [seq],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        json.map(|json| {
            serde_json::from_str(&json).map_err(|error| Error::Cache(error.to_string()))
        })
        .transpose()
    }

    pub(crate) fn remember_state_work(&self, seq: i64, work: &StateWork) -> Result<()> {
        let updated = self.conn.execute(
            "UPDATE pending_mutation SET issue_state_work = ?2 WHERE seq = ?1 AND status = 'in_flight'",
            params![seq, serde_json::to_string(work).expect("work serializes")],
        )?;
        if updated != 1 {
            return Err(Error::IssueState(
                "The queued issue state change is no longer current.".into(),
            ));
        }
        Ok(())
    }

    pub fn issue_state_pending(&self, account: &UserId, content: &ContentId) -> Result<bool> {
        state_pending(&self.conn, account.as_str(), content)
    }

    pub(crate) fn save_observed_issue_state(
        &self,
        account: &UserId,
        content: &ContentId,
        observed: &ObservedIssueState,
    ) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let revision = Self::next_issue_revision(&tx)?;
        let state = match observed.state {
            IssueState::Open => "open",
            IssueState::Closed => "closed",
        };
        tx.execute(&format!(
            "UPDATE issue SET content = json_set(content, '$.state', ?3),
             permissions = CASE WHEN permissions IS NULL THEN NULL
                 ELSE json_set(permissions, '$.close', json(?4), '$.reopen', json(?5)) END,
             fetched_at = {NOW}, revision = ?6
             WHERE host = 'github.com' AND account_id = ?1 AND content_id = ?2 AND json_extract(content, '$.kind') = 'issue'"),
            params![account.as_str(), content.as_str(), state, observed.can_close.to_string(), observed.can_reopen.to_string(), revision],
        )?;
        tx.commit()?;
        Ok(())
    }
}

pub(super) fn state_pending(conn: &Connection, account: &str, content: &ContentId) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pending_mutation
         WHERE COALESCE(account_id, project_account_id) = ?1 AND status IN ('pending', 'in_flight')
           AND json_extract(issue_state_work, '$.content') = ?2)",
        params![account, content.as_str()],
        |row| row.get(0),
    )?)
}
