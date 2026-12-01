//! The SQLite cache. It keeps two things apart: the last known server state, and the queue
//! of user intents GitHub has not confirmed yet. The displayed board is the first with the
//! second replayed on top.
//!
//! Only the sync engine writes the server tables (`write_snapshot`). A user action only
//! inserts into `pending_mutation` (`enqueue`), and the sender updates and deletes its rows.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::board::{self, project_board};
use crate::domain::{
    Board, ContentId, Field, FieldId, Issue, IssueActivity, IssueDescription, IssuePermissions,
    IssueState, Item, ItemContent, ItemId, Label, OptionId, OwnerProjects, ProjectId, ProjectList,
    ProjectMeta, ProjectSummary, PullRequestState, SelectOption, User, UserId, View, ViewId,
    ViewLayout,
};
use crate::error::{Error, Result};
use crate::intent::{self, Intent, Placement};
use crate::issue::IssueIntent;

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_card_details.sql"),
    include_str!("../migrations/0003_issue_description.sql"),
    include_str!("../migrations/0004_issues.sql"),
    include_str!("../migrations/0005_issue_complete.sql"),
    include_str!("../migrations/0006_issue_activity.sql"),
    include_str!("../migrations/0007_project_permissions.sql"),
    include_str!("../migrations/0008_issue_comments.sql"),
    include_str!("../migrations/0009_selected_repositories.sql"),
    include_str!("../migrations/0010_repository_issues.sql"),
    include_str!("../migrations/0011_project_accounts.sql"),
    include_str!("../migrations/0012_draft_body.sql"),
    include_str!("../migrations/0013_issue_publication.sql"),
    include_str!("../migrations/0014_deleted_issues.sql"),
    include_str!("../migrations/0015_issue_state.sql"),
    include_str!("../migrations/0016_issue_labels.sql"),
    include_str!("../migrations/0017_priority_sources.sql"),
];

#[path = "cache/deletion.rs"]
mod deletion;
#[path = "cache/dependencies.rs"]
mod dependencies;
#[path = "cache/issue_labels.rs"]
mod issue_labels;
#[path = "cache/issue_state.rs"]
mod issue_state;
#[path = "cache/priority.rs"]
mod priority;
use crate::issue::state::StateWork;

#[path = "cache/publication.rs"]
mod publication;

/// An acked row stays replayed until the snapshot reflects it, or for this many syncs.
/// Phase 2 saw 0 stale reads in 20 reads right after a move, so 2 is a safety margin.
const ACKED_SYNCS: i64 = 2;

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')";

pub struct Cache {
    conn: Connection,
    pinned_account: Option<UserId>,
}

/// A queued intent and its `pending_mutation.seq`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutation {
    pub seq: i64,
    pub intent: Intent,
    pub issue_state: Option<(UserId, ContentId)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueMutation {
    pub seq: i64,
    pub intent: IssueIntent,
}

impl Cache {
    /// `PLANCHE_CACHE`, else `cache.sqlite` in the platform's application data directory.
    pub fn default_path() -> Result<PathBuf> {
        if let Some(path) = std::env::var_os("PLANCHE_CACHE").filter(|p| !p.is_empty()) {
            return Ok(path.into());
        }

        Ok(crate::platform::data_dir()
            .map_err(|error| Error::Cache(error.to_string()))?
            .join("cache.sqlite"))
    }

    pub fn open_default() -> Result<Self> {
        Self::open(Self::default_path()?)
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();

        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::Cache(e.to_string()))?;
        }

        let mut conn = Connection::open(path)?;

        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut conn)?;

        Ok(Self {
            conn,
            pinned_account: None,
        })
    }

    pub fn bind_account(&mut self, account: UserId) {
        self.pinned_account = Some(account);
    }

    pub(crate) fn mutation_account(&self) -> Result<Option<UserId>> {
        match &self.pinned_account {
            Some(account) => Ok(Some(account.clone())),
            None => Ok(self.get("account_id")?.map(UserId)),
        }
    }

    pub fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        set_kv(&self.conn, key, value)
    }

    pub fn issue_description(
        &self,
        host: &str,
        account: &UserId,
        content: &ContentId,
    ) -> Result<Option<IssueDescription>> {
        let mut description = self.conn.query_row(
            "SELECT body, fetched_at FROM issue_description WHERE host = ?1 AND account_id = ?2 AND content_id = ?3 AND body IS NOT NULL",
            params![host, account.as_str(), content.as_str()],
            |row| Ok(IssueDescription { body: row.get(0)?, fetched_at: row.get(1)?, pending: false, error: None }),
        ).optional()?;

        if host == crate::description::HOST
            && let Some(description) = &mut description
        {
            let edit: Option<(String, String, Option<String>)> = self.conn.query_row(
                "SELECT json_extract(intent, '$.body'), status, last_error FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL AND json_extract(intent, '$.type') = 'update_body' ORDER BY seq DESC LIMIT 1",
                params![account.as_str(), content.as_str()], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            ).optional()?;

            if let Some((body, status, error)) = edit {
                description.body = body;
                description.pending = status != "unknown";
                description.error = if status == "unknown" { error } else { None };
            }
        }

        Ok(description)
    }

    pub fn issue_activity(
        &self,
        host: &str,
        account: &UserId,
        content: &ContentId,
    ) -> Result<Option<IssueActivity>> {
        let row: Option<(String, String)> = self.conn.query_row(
            "SELECT activity, fetched_at FROM issue_activity WHERE host = ?1 AND account_id = ?2 AND content_id = ?3 AND activity IS NOT NULL",
            params![host, account.as_str(), content.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;

        let activity = row
            .map(|(json, fetched_at)| {
                let mut activity: IssueActivity =
                    serde_json::from_str(&json).map_err(|error| Error::Cache(error.to_string()))?;

                activity.fetched_at = fetched_at;

                Ok::<_, Error>(activity)
            })
            .transpose()?;

        if host == crate::description::HOST {
            self.with_confirmed_comments(account, content, activity)
        } else {
            Ok(activity)
        }
    }

    pub fn begin_activity(&self, host: &str, account: &UserId, content: &ContentId) -> Result<i64> {
        Ok(self.conn.query_row(
            "INSERT INTO issue_activity (host, account_id, content_id, revision) VALUES (?1, ?2, ?3, 1)
             ON CONFLICT (host, account_id, content_id) DO UPDATE SET revision = revision + 1 RETURNING revision",
            params![host, account.as_str(), content.as_str()], |row| row.get(0),
        )?)
    }

    pub fn finish_activity(
        &self,
        host: &str,
        account: &UserId,
        content: &ContentId,
        revision: i64,
        activity: Option<&IssueActivity>,
    ) -> Result<Option<IssueActivity>> {
        let json =
            activity.map(|activity| serde_json::to_string(activity).expect("activity serializes"));
        let tx = self.conn.unchecked_transaction()?;
        let updated = tx.execute(&format!(
            "UPDATE issue_activity SET activity = ?5, fetched_at = CASE WHEN ?5 IS NULL THEN NULL ELSE {NOW} END
             WHERE host = ?1 AND account_id = ?2 AND content_id = ?3 AND revision = ?4
             AND NOT (?1 = 'github.com' AND EXISTS(SELECT 1 FROM deleted_issue WHERE content_id = ?3))"),
            params![host, account.as_str(), content.as_str(), revision, json],
        )?;

        if updated == 1 && activity.is_none() {
            self.invalidate_issue(host, account, content)?;
        }

        if updated == 1
            && host == crate::description::HOST
            && let Some(activity) = activity
        {
            comments::settle(&tx, account, content, activity)?;
        }

        tx.commit()?;

        self.issue_activity(host, account, content)
    }

    pub fn begin_description(
        &self,
        host: &str,
        account: &UserId,
        content: &ContentId,
    ) -> Result<i64> {
        Ok(self.conn.query_row(
            "INSERT INTO issue_description (host, account_id, content_id, revision) VALUES (?1, ?2, ?3, 1)
             ON CONFLICT (host, account_id, content_id) DO UPDATE SET revision = revision + 1 RETURNING revision",
            params![host, account.as_str(), content.as_str()], |row| row.get(0),
        )?)
    }

    pub fn finish_description(
        &self,
        host: &str,
        account: &UserId,
        content: &ContentId,
        revision: i64,
        body: Option<&str>,
    ) -> Result<Option<IssueDescription>> {
        let tx = self.conn.unchecked_transaction()?;

        // A refusal must also supersede an older successful request still in flight.
        let updated = tx.execute(&format!(
            "UPDATE issue_description SET body = ?5, fetched_at = CASE WHEN ?5 IS NULL THEN NULL ELSE {NOW} END
             WHERE host = ?1 AND account_id = ?2 AND content_id = ?3 AND revision = ?4
             AND NOT (?1 = 'github.com' AND EXISTS(SELECT 1 FROM deleted_issue WHERE content_id = ?3))"),
            params![host, account.as_str(), content.as_str(), revision, body],
        )?;

        if updated == 1 && body.is_none() {
            self.invalidate_issue(host, account, content)?;
        } else if updated == 1 && host == crate::description::HOST {
            Self::confirm_issue_body(&tx, account, content, body)?;
        }

        tx.commit()?;

        self.issue_description(host, account, content)
    }

    fn confirm_issue_body(
        conn: &Connection,
        account: &UserId,
        content: &ContentId,
        body: Option<&str>,
    ) -> Result<()> {
        // Retire older edits together so they cannot overwrite a later confirmed edit.
        conn.execute(
            "DELETE FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2
             AND project_id IS NULL AND status = 'acked' AND json_extract(intent, '$.type') = 'update_body'
             AND seq <= (SELECT MAX(seq) FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2
                 AND project_id IS NULL AND status = 'acked' AND json_extract(intent, '$.type') = 'update_body'
                 AND (json_extract(intent, '$.body') = ?3 OR acked_at_sync + 1 >= ?4))",
            params![account.as_str(), content.as_str(), body, ACKED_SYNCS],
        )?;
        conn.execute("UPDATE pending_mutation SET acked_at_sync = acked_at_sync + 1 WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL AND status = 'acked' AND json_extract(intent, '$.type') = 'update_body'", params![account.as_str(), content.as_str()])?;

        Ok(())
    }

    pub fn issue(
        &self,
        host: &str,
        account: &UserId,
        content: &ContentId,
    ) -> Result<Option<Issue>> {
        let row: Option<(String, Option<String>, String, bool)> = self.conn.query_row(
            "SELECT content, permissions, fetched_at, complete FROM issue WHERE host = ?1 AND account_id = ?2 AND content_id = ?3 AND content IS NOT NULL",
            params![host, account.as_str(), content.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        ).optional()?;

        row.map(|(json, permissions, fetched_at, complete)| {
            let mut issue = Issue {
                content: serde_json::from_str(&json)
                    .map_err(|error| Error::Cache(error.to_string()))?,
                complete,
                permissions: permissions
                    .map(|json| serde_json::from_str::<IssuePermissions>(&json))
                    .transpose()
                    .map_err(|error| Error::Cache(error.to_string()))?,
                fetched_at,
            };

            for intent in self.issue_intents(account)? {
                intent.apply(&mut issue.content);
            }

            Ok(issue)
        })
        .transpose()
    }

    pub fn begin_issue(&self, host: &str, account: &UserId, content: &ContentId) -> Result<i64> {
        let revision = Self::next_issue_revision(&self.conn)?;

        self.conn.execute(
            "INSERT INTO issue (host, account_id, content_id, revision) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (host, account_id, content_id) DO UPDATE SET revision = MAX(revision, excluded.revision)",
            params![host, account.as_str(), content.as_str(), revision],
        )?;

        Ok(revision)
    }

    pub(crate) fn issue_revision(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row(
                "SELECT CAST(value AS INTEGER) FROM kv WHERE key = 'issue_revision'",
                [],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }

    fn next_issue_revision(conn: &Connection) -> Result<i64> {
        Ok(conn.query_row(
            "INSERT INTO kv (key, value) VALUES ('issue_revision', '1') ON CONFLICT (key) DO UPDATE SET value = CAST(value AS INTEGER) + 1 RETURNING CAST(value AS INTEGER)", [], |row| row.get(0),
        )?)
    }

    pub fn finish_issue(
        &mut self,
        host: &str,
        account: &UserId,
        content: &ContentId,
        revision: i64,
        issue: Option<(&Issue, &str)>,
    ) -> Result<Option<Issue>> {
        let tx = self.write()?;
        let (json, permissions, body) = match issue {
            Some((issue, body)) => {
                if !matches!(&issue.content, ItemContent::Issue { id, .. } if id == content) {
                    return Err(Error::Decode(
                        "issue identity does not match the request".into(),
                    ));
                }

                (
                    Some(serde_json::to_string(&issue.content).expect("content serializes")),
                    issue.permissions.as_ref().map(|permissions| {
                        serde_json::to_string(permissions).expect("permissions serialize")
                    }),
                    Some(body),
                )
            }
            None => (None, None, None),
        };
        let updated = tx.execute(&format!(
            "UPDATE issue SET content = ?5, complete = 1, permissions = ?6, labels_verified_at = CASE WHEN ?5 IS NULL THEN NULL ELSE labels_verified_at END, fetched_at = CASE WHEN ?5 IS NULL THEN NULL ELSE {NOW} END
             WHERE host = ?1 AND account_id = ?2 AND content_id = ?3 AND revision = ?4
             AND NOT (?1 = 'github.com' AND EXISTS(SELECT 1 FROM deleted_issue WHERE content_id = ?3))"),
            params![host, account.as_str(), content.as_str(), revision, json, permissions],
        )?;

        if updated == 1 {
            tx.execute(&format!(
                "INSERT INTO issue_description (host, account_id, content_id, revision, body, fetched_at) VALUES (?1, ?2, ?3, 1, ?4, CASE WHEN ?4 IS NULL THEN NULL ELSE {NOW} END)
                 ON CONFLICT (host, account_id, content_id) DO UPDATE SET revision = revision + 1, body = excluded.body, fetched_at = excluded.fetched_at"),
                params![host, account.as_str(), content.as_str(), body],
            )?;

            if let Some((issue, _)) = issue {
                if issue
                    .permissions
                    .as_ref()
                    .is_some_and(|permissions| !permissions.label)
                {
                    issue_labels::clear(&tx, account, content)?;
                }
                if host == crate::description::HOST {
                    Self::confirm_issue_body(&tx, account, content, body)?;
                }

                let acked: Vec<(i64, String, i64)> = tx.prepare_cached(
                    "SELECT seq, intent, acked_at_sync FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL AND status = 'acked' ORDER BY seq",
                )?.query_map(params![account.as_str(), content.as_str()], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?.collect::<rusqlite::Result<_>>()?;

                for (seq, json, syncs) in acked {
                    let intent: IssueIntent = serde_json::from_str(&json)
                        .map_err(|error| Error::Cache(error.to_string()))?;

                    if matches!(intent, IssueIntent::UpdateBody { .. }) {
                        continue;
                    }

                    let mut projected = issue.content.clone();

                    intent.apply(&mut projected);

                    if projected == issue.content || syncs + 1 >= ACKED_SYNCS {
                        tx.execute("DELETE FROM pending_mutation WHERE seq = ?1", [seq])?;
                    } else {
                        tx.execute("UPDATE pending_mutation SET acked_at_sync = acked_at_sync + 1 WHERE seq = ?1", [seq])?;
                    }
                }
            } else {
                repository_issues::redact_issue(&tx, account, content)?;
                issue_labels::clear(&tx, account, content)?;
                let revision = Self::next_issue_revision(&tx)?;

                tx.execute("UPDATE issue SET revision = ?4 WHERE host = ?1 AND account_id = ?2 AND content_id = ?3", params![host, account.as_str(), content.as_str(), revision])?;
                tx.execute("DELETE FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL AND json_extract(intent, '$.type') != 'delete_issue'", params![account.as_str(), content.as_str()])?;
                tx.execute("UPDATE issue_comment SET entry = NULL, status = CASE WHEN status = 'sent' THEN 'sent' ELSE 'failed' END, error = 'Issue no longer accessible' WHERE account_id = ?1 AND content_id = ?2", params![account.as_str(), content.as_str()])?;
                tx.execute("UPDATE issue_activity SET activity = NULL, fetched_at = NULL, revision = revision + 1 WHERE host = ?1 AND account_id = ?2 AND content_id = ?3", params![host, account.as_str(), content.as_str()])?;
            }
        }

        tx.commit()?;

        self.issue(host, account, content)
    }

    pub(crate) fn invalidate_issue(
        &self,
        host: &str,
        account: &UserId,
        content: &ContentId,
    ) -> Result<()> {
        repository_issues::redact_issue(&self.conn, account, content)?;
        issue_labels::clear(&self.conn, account, content)?;
        let revision = Self::next_issue_revision(&self.conn)?;

        self.conn.execute(
            "INSERT INTO issue (host, account_id, content_id, revision) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (host, account_id, content_id) DO UPDATE SET content = NULL, permissions = NULL, fetched_at = NULL, labels_verified_at = NULL, revision = excluded.revision",
            params![host, account.as_str(), content.as_str(), revision],
        )?;
        self.conn.execute("DELETE FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL AND json_extract(intent, '$.type') != 'delete_issue'", params![account.as_str(), content.as_str()])?;
        self.conn.execute("UPDATE issue_description SET body = NULL, fetched_at = NULL, revision = revision + 1 WHERE host = ?1 AND account_id = ?2 AND content_id = ?3", params![host, account.as_str(), content.as_str()])?;
        self.conn.execute("UPDATE issue_activity SET activity = NULL, fetched_at = NULL, revision = revision + 1 WHERE host = ?1 AND account_id = ?2 AND content_id = ?3", params![host, account.as_str(), content.as_str()])?;
        self.conn.execute("UPDATE issue_comment SET entry = NULL, status = CASE WHEN status = 'sent' THEN 'sent' ELSE 'failed' END, error = 'Issue no longer accessible' WHERE account_id = ?1 AND content_id = ?2", params![account.as_str(), content.as_str()])?;

        Ok(())
    }

    /// The cached project `<owner>/<number>`, where `@me` is the viewer of the last sync.
    pub fn project_id(&self, owner: &str, number: u32) -> Result<Option<ProjectId>> {
        let owner = match owner {
            "@me" => match self.get("viewer_login")? {
                Some(login) => login,
                None => return Ok(None),
            },
            owner => owner.to_owned(),
        };

        Ok(self
            .conn
            .query_row(
                "SELECT id FROM project WHERE owner_login = ?1 COLLATE NOCASE AND number = ?2",
                params![owner, number],
                |r| r.get(0),
            )
            .optional()?
            .map(ProjectId))
    }

    pub fn project_owner_is_org(&self, owner: &str, number: u32) -> Result<Option<bool>> {
        let Some(project) = self.project_id(owner, number)? else {
            return Ok(None);
        };

        Ok(self.meta(&project)?.map(|meta| meta.owner_is_org))
    }

    /// When the last full sync of the project finished, in UTC.
    pub fn synced_at(&self, project: &ProjectId) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT items_synced_at FROM project WHERE id = ?1",
                [project.as_str()],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    /// The board as displayed: the snapshot with every queued intent replayed in order.
    pub fn board(&self, project: &ProjectId, view: Option<u32>) -> Result<Option<Board>> {
        let Some((meta, items)) = self.snapshot(project)? else {
            return Ok(None);
        };

        let mut board = board::project(&meta, view, &items, &self.intents(project)?)?;
        let unacked: Vec<ItemId> = {
            let mut statement = self.conn.prepare_cached(
                "SELECT DISTINCT item_id FROM pending_mutation
                 WHERE project_id = ?1 AND project_account_id IS ?2 AND status IN ('pending', 'in_flight', 'unknown')
                 AND NOT (status = 'unknown' AND json_extract(intent, '$.type') = 'update_draft')",
            )?;

            statement
                .query_map(
                    params![
                        project.as_str(),
                        self.mutation_account()?.as_ref().map(UserId::as_str)
                    ],
                    |r| r.get(0).map(ItemId),
                )?
                .collect::<rusqlite::Result<_>>()?
        };
        let changed: Vec<ItemId> = match self.get(&changed_key(project))? {
            Some(json) => serde_json::from_str(&json).map_err(|e| Error::Cache(e.to_string()))?,
            None => Vec::new(),
        };
        let failed_drafts: HashMap<ItemId, String> = self.conn.prepare_cached(
            "SELECT item_id, last_error FROM pending_mutation WHERE project_id = ?1 AND project_account_id IS ?2 AND status = 'unknown' AND json_extract(intent, '$.type') = 'update_draft' AND last_error IS NOT NULL ORDER BY seq",
        )?.query_map(params![project.as_str(), self.mutation_account()?.as_ref().map(UserId::as_str)], |row| Ok((ItemId(row.get(0)?), row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let account = self.get("account_id")?.map(UserId);
        let issue_intents = account
            .as_ref()
            .map(|account| self.issue_intents(account))
            .transpose()?
            .unwrap_or_default();
        let pending_issues: HashMap<ContentId, u32> = if let Some(account) = &account {
            self.conn.prepare_cached(
                "SELECT content_id, count(*) FROM pending_mutation WHERE account_id = ?1 AND project_id IS NULL AND status IN ('pending', 'in_flight') GROUP BY content_id",
            )?.query_map([account.as_str()], |row| Ok((ContentId(row.get(0)?), row.get(1)?)))?.collect::<rusqlite::Result<_>>()?
        } else {
            HashMap::new()
        };
        let mut issue_pending = 0;

        for card in board.columns.iter_mut().flat_map(|c| &mut c.cards) {
            for intent in &issue_intents {
                intent.apply(&mut card.content);
            }

            card.pending = unacked.contains(&card.item_id);
            card.updated_by_sync = changed.contains(&card.item_id);

            if let ItemContent::Draft { edit_error, .. } = &mut card.content {
                *edit_error = failed_drafts.get(&card.item_id).cloned();
            }

            if let ItemContent::Issue { id, .. } = &card.content {
                let pending = pending_issues.get(id).copied().unwrap_or(0);

                card.pending |= pending > 0;
                issue_pending += pending;
            }
        }

        board.pending_count = self.pending_count(project)? + issue_pending;
        board.synced_at = self.synced_at(project)?;

        Ok(Some(board))
    }

    /// The owner login and number of a cached project.
    pub fn project_ref(&self, project: &ProjectId) -> Result<Option<(String, u32)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT owner_login, number FROM project WHERE id = ?1",
                [project.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    pub fn activate_account(&self, account: &UserId) -> Result<()> {
        let previous = self.get("account_id")?;
        self.conn.execute("UPDATE pending_mutation SET project_account_id = ?1 WHERE project_id IS NOT NULL AND project_account_id IS NULL", [previous.as_deref().unwrap_or(account.as_str())])?;
        if previous.as_deref() == Some(account.as_str()) {
            let key = format!("account_projects:{}", account.as_str());
            if self.get(&key)?.is_none() {
                self.remember_projects(&self.projects()?)?;
            }
            return Ok(());
        }

        if let Some(previous) = previous {
            self.set(
                &format!("last_project:{previous}"),
                &self.get("last_project")?.unwrap_or_default(),
            )?;
        }
        self.set("account_id", account.as_str())?;
        if self
            .get(&format!("account_projects:{}", account.as_str()))?
            .is_none()
        {
            self.remember_projects(&ProjectList {
                owners: Vec::new(),
                sso_blocked: Vec::new(),
            })?;
        }
        self.set(
            "last_project",
            &self
                .get(&format!("last_project:{}", account.as_str()))?
                .unwrap_or_default(),
        )
    }

    pub fn remember_projects(&self, projects: &ProjectList) -> Result<()> {
        let account = self.get("account_id")?.ok_or(Error::NotSignedIn)?;
        let json =
            serde_json::to_string(projects).map_err(|error| Error::Cache(error.to_string()))?;

        self.set(&format!("account_projects:{account}"), &json)
    }

    pub fn account_projects(&self) -> Result<ProjectList> {
        let Some(account) = self.get("account_id")? else {
            return Ok(ProjectList {
                owners: Vec::new(),
                sso_blocked: Vec::new(),
            });
        };
        self.get(&format!("account_projects:{account}"))?
            .map(|json| {
                serde_json::from_str(&json).map_err(|error| Error::Cache(error.to_string()))
            })
            .transpose()
            .map(|projects| {
                projects.unwrap_or(ProjectList {
                    owners: Vec::new(),
                    sso_blocked: Vec::new(),
                })
            })
    }

    /// The cached projects by owner, for a project list without the network.
    pub fn projects(&self) -> Result<ProjectList> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, owner_login, owner_kind, number, title, url, closed FROM project
             ORDER BY owner_kind = 'org', owner_login COLLATE NOCASE, number",
        )?;
        let mut owners: Vec<OwnerProjects> = Vec::new();

        for row in statement.query_map([], |r| {
            Ok((
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)? == "org",
                ProjectSummary {
                    id: ProjectId(r.get(0)?),
                    number: r.get(3)?,
                    title: r.get(4)?,
                    url: r.get(5)?,
                    closed: r.get(6)?,
                },
            ))
        })? {
            let (login, is_org, project) = row?;

            match owners.last_mut() {
                Some(owner) if owner.login == login => owner.projects.push(project),
                _ => owners.push(OwnerProjects {
                    login,
                    is_org,
                    projects: vec![project],
                }),
            }
        }

        Ok(ProjectList {
            owners,
            sso_blocked: Vec::new(),
        })
    }

    /// Saves a complete GitHub listing and purges projects no saved account can access.
    pub fn reconcile_projects(&mut self, list: &ProjectList) -> Result<()> {
        let mut ids: Vec<ProjectId> = list
            .owners
            .iter()
            .flat_map(|owner| owner.projects.iter().map(|project| project.id.clone()))
            .collect();
        let account_key = self
            .get("account_id")?
            .map(|id| format!("account_projects:{id}"));
        let tx = self.write()?;

        for json in tx
            .prepare_cached(
                "SELECT value FROM kv WHERE key GLOB 'account_projects:*' AND key <> ?1",
            )?
            .query_map([account_key.as_deref().unwrap_or("")], |row| {
                row.get::<_, String>(0)
            })?
        {
            let other: ProjectList =
                serde_json::from_str(&json?).map_err(|error| Error::Cache(error.to_string()))?;

            ids.extend(
                other
                    .owners
                    .into_iter()
                    .flat_map(|owner| owner.projects.into_iter().map(|project| project.id)),
            );
        }

        let ids = serde_json::to_string(&ids).expect("ids serialize");
        let removed: Vec<ProjectId> = tx
            .prepare_cached(
                "SELECT id FROM project WHERE id NOT IN (SELECT value FROM json_each(?1))",
            )?
            .query_map([ids], |row| row.get(0).map(ProjectId))?
            .collect::<rusqlite::Result<_>>()?;

        for project in removed {
            let revision = Self::next_issue_revision(&tx)?;

            // Share the snapshot revision so an older in-flight fetch cannot undo the refusal.
            set_kv(
                &tx,
                &format!("project_invalidated:{project}"),
                &revision.to_string(),
            )?;
            tx.execute("DELETE FROM project WHERE id = ?1", [project.as_str()])?;
            tx.execute(
                "DELETE FROM kv WHERE key = ?1 OR ((key = 'last_project' OR key GLOB 'last_project:*') AND value = ?2)",
                params![changed_key(&project), project.as_str()],
            )?;
        }

        if let Some(key) = account_key {
            set_kv(
                &tx,
                &key,
                &serde_json::to_string(list).expect("projects serialize"),
            )?;
        }

        tx.commit()?;

        Ok(())
    }

    /// The last known server state of the project.
    pub fn snapshot(&self, project: &ProjectId) -> Result<Option<(ProjectMeta, Vec<Item>)>> {
        let Some(meta) = self.meta(project)? else {
            return Ok(None);
        };

        Ok(Some((meta, self.items(project)?)))
    }

    /// Every queued intent of the project in order, sent or not.
    pub fn intents(&self, project: &ProjectId) -> Result<Vec<Intent>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT intent FROM pending_mutation WHERE project_id = ?1 AND project_account_id IS ?2 ORDER BY seq",
        )?;
        let rows = statement.query_map(
            params![
                project.as_str(),
                self.mutation_account()?.as_ref().map(UserId::as_str)
            ],
            |r| r.get::<_, String>(0),
        )?;

        rows.map(|json| decode_intent(&json?)).collect()
    }

    /// Queued intents of the project that GitHub has not acknowledged yet.
    pub fn pending_count(&self, project: &ProjectId) -> Result<u32> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM pending_mutation
             WHERE project_id = ?1 AND project_account_id IS ?2 AND status IN ('pending', 'in_flight', 'unknown')
             AND NOT (status = 'unknown' AND json_extract(intent, '$.type') = 'update_draft')",
            params![project.as_str(), self.mutation_account()?.as_ref().map(UserId::as_str)],
            |r| r.get(0),
        )?)
    }

    /// Queues a user action. A `MoveCard` replaces a `MoveCard` still pending on the same
    /// card, so only the last one is sent. A `Keep` placement inherits the replaced one's.
    pub fn enqueue(&mut self, intent: &Intent) -> Result<i64> {
        let (project_id, item_id) = (intent.project_id(), intent.item_id());
        let content = match intent {
            Intent::AddExisting { content_id, .. } => Some(content_id),
            Intent::Unarchive { card, .. } => match &card.content {
                ItemContent::Issue { id, .. } => Some(id),
                _ => None,
            },
            _ => None,
        };
        if !matches!(intent, Intent::SetAssignees { .. }) {
            let meta = self.meta(project_id)?;
            if meta.as_ref().is_some_and(|meta| !meta.can_update)
                || (meta.is_none()
                    && matches!(
                        intent,
                        Intent::AddExisting { .. } | Intent::RemoveFromProject { .. }
                    ))
            {
                return Err(Error::ReadOnlyProject);
            }
            if let Intent::MoveCard { field_id, .. } = intent
                && meta.as_ref().is_some_and(|meta| {
                    meta.fields
                        .iter()
                        .any(|field| field.id == *field_id && field.is_issue_field == Some(true))
                })
            {
                return Err(Error::IssuePriority("This column uses an organization issue field. Choose the organization source in the issue's priority editor.".into()));
            }
            if let Intent::AddExisting {
                content_id,
                status,
                linked_item_id,
                ..
            } = intent
            {
                if linked_item_id.is_some()
                    || content_id.as_str().is_empty()
                    || item_id.as_str() != format!("existing:{content_id}")
                {
                    return Err(Error::ProjectItem(
                        "Choose an issue or pull request to add.".into(),
                    ));
                }
                if let Some(status) = status
                    && !meta.is_some_and(|meta| {
                        meta.fields.iter().any(|field| {
                            field.id == status.field_id
                                && field.is_issue_field != Some(true)
                                && field.name.eq_ignore_ascii_case("Status")
                                && field.options.as_ref().is_some_and(|options| {
                                    options.iter().any(|option| option.id == status.option_id)
                                })
                        })
                    })
                {
                    return Err(Error::ProjectItem(
                        "That Project status no longer exists. Sync and choose another status."
                            .into(),
                    ));
                }
            }
        }

        if let Intent::SetProjectPriority { field_id, to, .. } = intent {
            let context = self
                .project_priority(project_id, item_id)?
                .ok_or_else(|| Error::CardNotFound(item_id.to_string()))?;
            context.validate(field_id, to.as_ref())?;
        }

        if matches!(intent, Intent::UpdateDraft { .. }) {
            let board = self
                .board(project_id, None)?
                .ok_or_else(|| Error::CardNotFound(item_id.to_string()))?;

            intent::to_operations(intent, &board)?;
        }

        let account = self.mutation_account()?;
        let state_work = if let (
            Some(account),
            Intent::MoveCard {
                field_id,
                to: Some(option),
                ..
            },
        ) = (&account, intent)
        {
            self.mapped_issue_move(account, project_id, item_id, field_id, option)?
        } else {
            None
        };
        let account = account.as_ref().map(UserId::as_str);
        let tx = self.write()?;
        if let Some(content) = content
            && deletion::is_deleted(&tx, content)?
        {
            return Err(Error::IssueDeletion(
                "This issue was deleted on GitHub.".into(),
            ));
        }
        if matches!(intent, Intent::RemoveFromProject { .. }) && !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM item WHERE id = ?1 AND project_id = ?2 AND kind IN ('ISSUE', 'PULL_REQUEST'))",
            params![item_id.as_str(), project_id.as_str()],
            |row| row.get::<_, bool>(0),
        )? {
            return Err(Error::CardNotFound(item_id.to_string()));
        }
        if matches!(
            intent,
            Intent::AddExisting { .. } | Intent::RemoveFromProject { .. }
        ) {
            let existing = tx
                .query_row(
                    "SELECT seq, intent FROM pending_mutation
                 WHERE item_id = ?1 AND project_id = ?2 AND project_account_id IS ?3
                 AND status IN ('pending', 'in_flight')
                 AND json_extract(intent, '$.type') IN ('add_existing', 'remove_from_project')",
                    params![item_id.as_str(), project_id.as_str(), account],
                    |row| Ok((row.get(0)?, row.get::<_, String>(1)?)),
                )
                .optional()?;
            if let Some((seq, existing)) = existing {
                let mut existing = decode_intent(&existing)?;
                if let Intent::AddExisting { linked_item_id, .. } = &mut existing {
                    *linked_item_id = None;
                }
                return if existing == *intent {
                    Ok(seq)
                } else {
                    Err(Error::ProjectItem(
                        "Wait for the pending Project change to finish.".into(),
                    ))
                };
            }
        }
        let converting = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pending_mutation WHERE account_id = ?1
             AND status IN ('pending', 'in_flight') AND json_extract(intent, '$.action.type') = 'convert'
             AND json_extract(intent, '$.action.project_id') = ?2 AND json_extract(intent, '$.action.item_id') = ?3)",
            params![account, project_id.as_str(), item_id.as_str()],
            |row| row.get::<_, bool>(0),
        )?;
        if converting {
            return Err(Error::InvalidDraft(
                "Wait for the draft conversion to finish.".into(),
            ));
        }
        let mut intent = intent.clone();

        if let Intent::MoveCard { placement, .. } = &mut intent {
            let busy: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pending_mutation WHERE project_id = ?1 AND item_id = ?2
                 AND project_account_id IS ?3 AND issue_state_work IS NOT NULL
                 AND (status = 'in_flight' OR (status = 'pending' AND json_extract(issue_state_work, '$.baseline') IS NOT NULL)))",
                params![project_id.as_str(), item_id.as_str(), account], |row| row.get(0),
            )?;
            if busy {
                return Err(Error::IssueState(
                    "Wait for the current mapped move to finish.".into(),
                ));
            }
            const PENDING_MOVES: &str = "FROM pending_mutation
                WHERE project_id = ?1 AND item_id = ?2 AND project_account_id IS ?3 AND status = 'pending'
                AND json_extract(intent, '$.type') = 'move_card'
                AND (issue_state_work IS NULL OR json_extract(issue_state_work, '$.baseline') IS NULL)";

            let replaced: Option<String> = tx
                .query_row(
                    &format!("SELECT intent {PENDING_MOVES} ORDER BY seq DESC LIMIT 1"),
                    params![project_id.as_str(), item_id.as_str(), account],
                    |r| r.get(0),
                )
                .optional()?;

            if let (Some(replaced), Placement::Keep) = (replaced, &placement)
                && let Intent::MoveCard {
                    placement: previous,
                    ..
                } = decode_intent(&replaced)?
            {
                *placement = previous;
            }

            tx.execute(
                &format!("DELETE {PENDING_MOVES}"),
                params![project_id.as_str(), item_id.as_str(), account],
            )?;
        }

        if let (Some(account), Some(work)) = (account, &state_work)
            && issue_state::state_pending(&tx, account, &work.content)?
        {
            return Err(Error::IssueState(
                "Wait for the current issue state change to finish.".into(),
            ));
        }
        tx.execute(
            &format!(
                "INSERT INTO pending_mutation (project_id, item_id, intent, project_account_id, issue_state_work, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, {NOW})"
            ),
            params![
                project_id.as_str(),
                item_id.as_str(),
                encode_intent(&intent),
                account,
                state_work.map(|work| serde_json::to_string(&work).expect("work serializes"))
            ],
        )?;

        let seq = tx.last_insert_rowid();
        if matches!(intent, Intent::UpdateDraft { .. }) {
            supersede_draft_fields(&tx, seq, "pending")?;
        }

        tx.commit()?;

        Ok(seq)
    }

    pub fn enqueue_issue(&mut self, account: &UserId, intent: &IssueIntent) -> Result<i64> {
        let state_work = if let IssueIntent::SetState { content_id, target } = intent {
            let issue = self
                .issue(crate::description::HOST, account, content_id)?
                .ok_or(Error::Http(404))?;
            let ItemContent::Issue { state, .. } = issue.content else {
                return Err(Error::Http(404));
            };
            Some(StateWork::new(content_id.clone(), *target, state))
        } else {
            None
        };
        let tx = self.write()?;

        if state_work.is_some()
            && issue_state::state_pending(&tx, account.as_str(), intent.content_id())?
        {
            return Err(Error::IssueState(
                "Wait for the current issue state change to finish.".into(),
            ));
        }
        if deletion::is_deleted(&tx, intent.content_id())? {
            return Err(Error::IssueDeletion(
                "This issue was deleted on GitHub.".into(),
            ));
        }
        if matches!(intent, IssueIntent::DeleteIssue { .. })
            && deletion::pending(&tx, account, intent.content_id())?
        {
            return Err(Error::IssueDeletion(
                "This issue already has a queued deletion.".into(),
            ));
        }

        if let IssueIntent::ChangeDependency { content_id, change } = intent {
            let (dependent, blocker) = change.endpoints(content_id)?;
            if deletion::is_deleted(&tx, &change.other)?
                || dependencies::pending(&tx, account, dependent)?
                || dependencies::pending(&tx, account, blocker)?
            {
                return Err(Error::IssueDependency(
                    "A related issue was deleted or has a dependency change pending.".into(),
                ));
            }
        }

        if matches!(intent, IssueIntent::ChangeSubIssue { .. })
            && has_sub_issue_change(&tx, account, intent.content_id())?
        {
            return Err(Error::SubIssue(
                "Wait for the current sub-issue change to finish.".into(),
            ));
        }

        if matches!(intent, IssueIntent::UpdateBody { .. }) {
            tx.execute("DELETE FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL AND status IN ('pending', 'unknown') AND json_extract(intent, '$.type') = 'update_body'", params![account.as_str(), intent.content_id().as_str()])?;
        }

        if let IssueIntent::AddComment {
            content_id,
            request_id,
            body,
        } = intent
        {
            if body.trim().is_empty()
                || request_id.is_empty()
                || request_id.len() > 64
                || !request_id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            {
                return Err(Error::InvalidComment(
                    "A comment needs text and a valid request ID.".into(),
                ));
            }

            let existing: Option<(i64, String, String, String)> = tx.query_row(
                "SELECT seq, content_id, body, status FROM issue_comment WHERE account_id = ?1 AND request_id = ?2",
                params![account.as_str(), request_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            ).optional()?;

            if let Some((seq, content, saved, status)) = existing {
                if content != content_id.as_str() || saved != *body {
                    return Err(Error::InvalidComment(
                        "This request ID already belongs to a different comment.".into(),
                    ));
                }

                if status != "failed" {
                    return Ok(seq);
                }
            }
        }

        tx.execute(&format!(
            "INSERT INTO pending_mutation (account_id, content_id, intent, issue_state_work, created_at) VALUES (?1, ?2, ?3, ?4, {NOW})"),
            params![account.as_str(), intent.content_id().as_str(), serde_json::to_string(intent).expect("intent serializes"), state_work.map(|work| serde_json::to_string(&work).expect("work serializes"))],
        )?;
        let seq = tx.last_insert_rowid();

        if let IssueIntent::AddComment {
            content_id,
            request_id,
            body,
        } = intent
        {
            tx.execute("INSERT INTO issue_comment (account_id, request_id, content_id, seq, body, status) VALUES (?1, ?2, ?3, ?4, ?5, 'queued') ON CONFLICT (account_id, request_id) DO UPDATE SET seq = excluded.seq, status = 'queued', error = NULL",
                params![account.as_str(), request_id, content_id.as_str(), seq, body])?;
        }

        tx.commit()?;

        Ok(seq)
    }

    pub fn issue_intents(&self, account: &UserId) -> Result<Vec<IssueIntent>> {
        let mut statement = self.conn.prepare_cached("SELECT intent FROM pending_mutation WHERE account_id = ?1 AND project_id IS NULL AND json_extract(intent, '$.type') != 'publish' ORDER BY seq")?;

        statement
            .query_map([account.as_str()], |row| row.get::<_, String>(0))?
            .map(|json| {
                serde_json::from_str(&json?).map_err(|error| Error::Cache(error.to_string()))
            })
            .collect()
    }

    pub(crate) fn fail_issue_body(&self, seq: i64, error: &str) -> Result<()> {
        // Unknown rows wait for an explicit retry, preserving refused Markdown edits on disk.
        self.conn.execute("UPDATE pending_mutation SET status = 'unknown', last_error = ?2 WHERE seq = ?1 AND project_id IS NULL AND json_extract(intent, '$.type') = 'update_body'", params![seq, error])?;

        Ok(())
    }

    /// Puts rows a dead process left in flight back in the queue. Sending a move or an
    /// assignment twice converges. A `CreateDraft` is not idempotent: it waits as `unknown`
    /// for the next snapshot, which shows whether GitHub created the draft.
    pub fn reset_in_flight(&self) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE pending_mutation
             SET status = CASE json_extract(intent, '$.type')
                 WHEN 'create_draft' THEN 'unknown' ELSE 'pending' END
             WHERE status = 'in_flight' AND project_id IS NOT NULL AND project_account_id IS ?1",
            [self.mutation_account()?.as_ref().map(UserId::as_str)],
        )?)
    }

    pub fn reset_issue_in_flight(&self, account: &UserId) -> Result<usize> {
        self.reset_publications(account)?;
        self.conn.execute(
            "DELETE FROM pending_mutation WHERE status = 'in_flight' AND project_id IS NULL
             AND account_id = ?1 AND json_extract(intent, '$.type') = 'change_sub_issue'",
            [account.as_str()],
        )?;

        Ok(self.conn.execute(
            "UPDATE pending_mutation SET status = 'pending'
             WHERE status = 'in_flight' AND project_id IS NULL AND account_id = ?1",
            [account.as_str()],
        )?)
    }

    pub fn sub_issue_change_pending(&self, account: &UserId, content: &ContentId) -> Result<bool> {
        has_sub_issue_change(&self.conn, account, content)
    }

    /// Marks the oldest pending row of the project in flight and returns it. The update only
    /// matches a pending row, so two processes never claim the same one.
    pub fn claim_next(&self, project: &ProjectId) -> Result<Option<Mutation>> {
        self.claim(Some(project), self.mutation_account()?.as_ref())?
            .map(|(seq, json)| {
                Ok(Mutation {
                    seq,
                    intent: decode_intent(&json)?,
                    issue_state: None,
                })
            })
            .transpose()
    }

    pub fn claim_issue(&self, account: &UserId) -> Result<Option<IssueMutation>> {
        self.claim(None, Some(account))?
            .map(|(seq, json)| {
                Ok(IssueMutation {
                    seq,
                    intent: serde_json::from_str(&json)
                        .map_err(|error| Error::Cache(error.to_string()))?,
                })
            })
            .transpose()
    }

    fn claim(
        &self,
        project: Option<&ProjectId>,
        account: Option<&UserId>,
    ) -> Result<Option<(i64, String)>> {
        loop {
            let Some((seq, json)) = self
                .conn
                .query_row(
                    "SELECT seq, intent FROM pending_mutation
                     WHERE project_id IS ?1 AND (CASE WHEN project_id IS NULL THEN account_id ELSE project_account_id END) IS ?2 AND status = 'pending' ORDER BY seq LIMIT 1",
                    params![project.map(ProjectId::as_str), account.map(UserId::as_str)],
                    |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?
            else {
                return Ok(None);
            };

            let claimed = self.conn.execute(
                "UPDATE pending_mutation SET status = 'in_flight', attempts = attempts + 1
                 WHERE seq = ?1 AND status = 'pending'",
                [seq],
            )?;

            if claimed == 1 {
                return Ok(Some((seq, json)));
            }
        }
    }

    /// GitHub accepted the row. It stays replayed until a snapshot reflects it.
    pub fn ack(&self, seq: i64) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE pending_mutation SET status = 'acked', acked_at_sync = 0, last_error = NULL
             WHERE seq = ?1",
            [seq],
        )?;
        supersede_draft_fields(&tx, seq, "acked")?;
        tx.commit()?;

        Ok(())
    }

    /// A transient failure: the row goes back in the queue.
    pub fn release(&self, seq: i64, error: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE pending_mutation SET status = 'pending', last_error = ?2 WHERE seq = ?1",
            params![seq, error],
        )?;

        Ok(())
    }

    pub(crate) fn continue_after_link(&self, mutation: &Mutation) -> Result<()> {
        self.conn.execute(
            "UPDATE pending_mutation SET intent = ?2, status = 'pending', last_error = NULL
             WHERE seq = ?1 AND status = 'in_flight'",
            params![mutation.seq, encode_intent(&mutation.intent)],
        )?;

        Ok(())
    }

    /// A definitive failure: dropping the row is the rollback, the replay gives the server state.
    pub fn remove(&self, seq: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM pending_mutation WHERE seq = ?1", [seq])?;

        Ok(())
    }

    pub(crate) fn fail_draft(&self, seq: i64, error: &str) -> Result<()> {
        self.conn.execute("UPDATE pending_mutation SET status = 'unknown', last_error = ?2 WHERE seq = ?1 AND json_extract(intent, '$.type') = 'update_draft'", params![seq, error])?;

        Ok(())
    }

    /// Replaces the project's server state with a full fetch, in one transaction, then
    /// retires the acked rows the new snapshot reflects. Only the sync engine calls it.
    /// `viewer` is true when the fetch asked for `@me`, so `@me` resolves offline.
    pub fn write_snapshot(
        &mut self,
        meta: &ProjectMeta,
        items: &[Item],
        viewer: bool,
    ) -> Result<()> {
        let account = self.get("account_id")?.map(UserId);

        self.write_snapshot_at(
            meta,
            items,
            viewer,
            self.issue_revision()?,
            account.as_ref(),
        )
    }

    pub(crate) fn write_snapshot_at(
        &mut self,
        meta: &ProjectMeta,
        items: &[Item],
        viewer: bool,
        revision: i64,
        account: Option<&UserId>,
    ) -> Result<()> {
        let before: HashMap<ItemId, Item> = self
            .items(&meta.id)?
            .into_iter()
            .map(|i| (i.id.clone(), i))
            .collect();
        let mutation_account = self.mutation_account()?;
        let tx = self.write()?;
        let project = meta.id.as_str();
        let deleted = deletion::deleted_issue_ids(&tx)?;
        let filtered;
        let items = if items.iter().any(
            |item| matches!(&item.content, ItemContent::Issue { id, .. } if deleted.contains(id)),
        ) {
            filtered = items.iter().filter(|item| !matches!(&item.content, ItemContent::Issue { id, .. } if deleted.contains(id))).cloned().collect::<Vec<_>>();
            &filtered
        } else {
            items
        };

        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM kv WHERE key = ?1 AND CAST(value AS INTEGER) > ?2)",
            params![format!("project_invalidated:{project}"), revision],
            |row| row.get::<_, bool>(0),
        )? {
            return Err(Error::ProjectNotFound {
                owner: meta.owner.clone(),
                number: meta.number,
            });
        }

        // A project deleted and recreated under the same number has a new ID.
        tx.execute(
            "DELETE FROM project WHERE owner_login = ?1 COLLATE NOCASE AND number = ?2 AND id <> ?3",
            params![meta.owner, meta.number, project],
        )?;
        tx.execute(
            &format!(
                "INSERT INTO project (id, owner_login, owner_kind, number, title, url, updated_at,
                                      meta_synced_at, items_synced_at, can_update)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, {NOW}, {NOW}, ?8)
                 ON CONFLICT (id) DO UPDATE SET
                   owner_login = excluded.owner_login, owner_kind = excluded.owner_kind,
                   number = excluded.number, title = excluded.title, url = excluded.url,
                   updated_at = excluded.updated_at, meta_synced_at = excluded.meta_synced_at,
                   items_synced_at = excluded.items_synced_at, can_update = excluded.can_update"
            ),
            params![
                project,
                meta.owner,
                if meta.owner_is_org { "org" } else { "user" },
                meta.number,
                meta.title,
                meta.url,
                meta.updated_at,
                meta.can_update,
            ],
        )?;

        // ponytail: delete and reinsert instead of a per-row upsert. Same end state, and the
        // cascades clear values, assignees and labels. Fine at 1000 items.
        for table in ["item", "view", "field"] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE project_id = ?1"),
                [project],
            )?;
        }

        write_meta(&tx, meta)?;
        if let Some(account) = account {
            issue_state::prune_mappings(&tx, account, meta)?;
        }
        write_items(&tx, meta, items)?;

        if let Some(account) = account {
            for item in items {
                if let ItemContent::Issue { id, .. } = &item.content {
                    tx.execute(&format!(
                        "INSERT INTO issue (host, account_id, content_id, content, fetched_at, revision) VALUES (?1, ?2, ?3, ?4, {NOW}, ?5)
                         ON CONFLICT (host, account_id, content_id) DO UPDATE SET content = excluded.content, complete = 0, fetched_at = excluded.fetched_at, labels_verified_at = NULL, revision = excluded.revision
                         WHERE issue.revision <= excluded.revision"),
                        params![crate::description::HOST, account.as_str(), id.as_str(), serde_json::to_string(&item.content).expect("content serializes"), revision],
                    )?;
                }
            }
        }

        if viewer {
            set_kv(&tx, "viewer_login", &meta.owner)?;
        }

        // Our own acked moves come back in this snapshot. They are not news from the server.
        let acked: Vec<ItemId> = tx
            .prepare_cached(
                "SELECT item_id FROM pending_mutation
                 WHERE project_id = ?1 AND project_account_id IS ?2 AND status = 'acked' AND item_id IS NOT NULL",
            )?
            .query_map(params![project, mutation_account.as_ref().map(UserId::as_str)], |r| r.get(0).map(ItemId))?
            .collect::<rusqlite::Result<_>>()?;
        let changed: Vec<&ItemId> = if before.is_empty() {
            Vec::new()
        } else {
            items
                .iter()
                .filter(|i| before.get(&i.id) != Some(*i) && !acked.contains(&i.id))
                .map(|i| &i.id)
                .collect()
        };

        set_kv(
            &tx,
            &changed_key(&meta.id),
            &serde_json::to_string(&changed).expect("ids serialize"),
        )?;
        settle_acked(
            &tx,
            &meta.id,
            mutation_account.as_ref(),
            project_board(meta, None, items).ok(),
        )?;
        tx.commit()?;

        Ok(())
    }

    /// `BEGIN IMMEDIATE`, so a writer waits on `busy_timeout` instead of failing on upgrade.
    fn write(&mut self) -> Result<Transaction<'_>> {
        Ok(self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?)
    }

    /// The cached metadata of the project: fields, options and views.
    pub fn meta(&self, project: &ProjectId) -> Result<Option<ProjectMeta>> {
        let id = project.as_str();

        let Some(mut meta) = self
            .conn
            .query_row(
                "SELECT number, title, url, owner_login, owner_kind, updated_at, can_update
                 FROM project WHERE id = ?1",
                [id],
                |r| {
                    Ok(ProjectMeta {
                        id: project.clone(),
                        number: r.get(0)?,
                        title: r.get(1)?,
                        url: r.get(2)?,
                        owner: r.get(3)?,
                        owner_is_org: r.get::<_, String>(4)? == "org",
                        updated_at: r.get(5)?,
                        can_update: r.get(6)?,
                        fields: Vec::new(),
                        views: Vec::new(),
                    })
                },
            )
            .optional()?
        else {
            return Ok(None);
        };

        let mut options: HashMap<String, Vec<SelectOption>> = HashMap::new();
        let mut statement = self.conn.prepare_cached(
            "SELECT o.field_id, o.id, o.name, o.color FROM field_option o
             JOIN field f ON f.id = o.field_id WHERE f.project_id = ?1 ORDER BY o.position",
        )?;

        for row in statement.query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                SelectOption {
                    id: OptionId(r.get(1)?),
                    name: r.get(2)?,
                    color: r.get(3)?,
                },
            ))
        })? {
            let (field, option) = row?;

            options.entry(field).or_default().push(option);
        }

        let mut statement = self.conn.prepare_cached(
            "SELECT id, name, data_type, is_issue_field FROM field WHERE project_id = ?1 ORDER BY position",
        )?;

        meta.fields = statement
            .query_map([id], |r| {
                let id: String = r.get(0)?;
                let data_type: String = r.get(2)?;
                let single_select = data_type == "SINGLE_SELECT";

                Ok(Field {
                    is_issue_field: r.get(3)?,
                    options: single_select.then(|| options.remove(&id).unwrap_or_default()),
                    id: FieldId(id),
                    name: r.get(1)?,
                    data_type,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut statement = self.conn.prepare_cached(
            "SELECT id, number, name, layout, filter, column_field_id, manual_order FROM view
             WHERE project_id = ?1 ORDER BY rowid",
        )?;

        meta.views = statement
            .query_map([id], |r| {
                let layout = match r.get::<_, String>(3)?.as_str() {
                    "BOARD_LAYOUT" => ViewLayout::Board,
                    "TABLE_LAYOUT" => ViewLayout::Table,
                    _ => ViewLayout::Roadmap,
                };

                Ok(View {
                    id: ViewId(r.get(0)?),
                    number: r.get(1)?,
                    name: r.get(2)?,
                    layout,
                    filter: r.get(4)?,
                    group_by: r.get::<_, Option<String>>(5)?.map(FieldId),
                    manual_order: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        Ok(Some(meta))
    }

    fn items(&self, project: &ProjectId) -> Result<Vec<Item>> {
        let id = project.as_str();
        let mut statement = self.conn.prepare_cached(
            "SELECT item.id, item.kind, item.content_id, item.title, item.number, item.url, item.repo,
                    COALESCE(UPPER(json_extract(issue.content, '$.state')), item.state),
                    item.is_draft_pr, item.is_archived, item.updated_at, item.details, item.draft_body
             FROM item LEFT JOIN issue ON item.kind = 'ISSUE' AND issue.host = 'github.com'
                  AND issue.account_id = ?2 AND issue.content_id = item.content_id
             WHERE item.project_id = ?1 ORDER BY item.position",
        )?;
        let mut rows: Vec<ItemRow> = statement
            .query_map(
                params![id, self.mutation_account()?.as_ref().map(UserId::as_str)],
                |r| {
                    Ok(ItemRow {
                        id: r.get(0)?,
                        kind: r.get(1)?,
                        content_id: r.get(2)?,
                        title: r.get(3)?,
                        number: r.get(4)?,
                        url: r.get(5)?,
                        repo: r.get(6)?,
                        state: r.get(7)?,
                        is_draft_pr: r.get(8)?,
                        archived: r.get(9)?,
                        updated_at: r.get(10)?,
                        details: r.get(11)?,
                        draft_body: r.get(12)?,
                        single_selects: Vec::new(),
                        assignees: Vec::new(),
                        labels: Vec::new(),
                    })
                },
            )?
            .collect::<rusqlite::Result<_>>()?;
        let index: HashMap<String, usize> = rows
            .iter()
            .enumerate()
            .map(|(i, row)| (row.id.clone(), i))
            .collect();

        let mut statement = self.conn.prepare_cached(
            "SELECT v.item_id, v.field_id, v.option_id FROM item_field_value v
             JOIN item i ON i.id = v.item_id
             WHERE i.project_id = ?1 AND v.option_id IS NOT NULL ORDER BY v.rowid",
        )?;

        for row in
            statement.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))?
        {
            let (item, field, option) = row?;

            rows[index[&item]]
                .single_selects
                .push((FieldId(field), OptionId(option)));
        }

        let mut statement = self.conn.prepare_cached(
            "SELECT a.item_id, u.id, u.login, u.avatar_url FROM item_assignee a
             JOIN item i ON i.id = a.item_id JOIN gh_user u ON u.id = a.user_id
             WHERE i.project_id = ?1 ORDER BY a.rowid",
        )?;

        for row in statement.query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                User {
                    id: UserId(r.get(1)?),
                    login: r.get(2)?,
                    avatar_url: r.get(3)?,
                },
            ))
        })? {
            let (item, user) = row?;

            rows[index[&item]].assignees.push(user);
        }

        let mut statement = self.conn.prepare_cached(
            "SELECT l.item_id, l.name, l.color, l.label_id FROM item_label l
             JOIN item i ON i.id = l.item_id WHERE i.project_id = ?1 ORDER BY l.rowid",
        )?;

        for row in statement.query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Label {
                    id: r.get(3)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                },
            ))
        })? {
            let (item, label) = row?;

            rows[index[&item]].labels.push(label);
        }

        let shared: HashMap<ContentId, Option<ItemContent>> =
            if let Some(account) = self.get("account_id")? {
                let mut statement = self.conn.prepare_cached(
                    "SELECT content_id, content FROM issue WHERE host = ?1 AND account_id = ?2
                 AND content_id IN (SELECT content_id FROM item WHERE project_id = ?3)",
                )?;

                statement
                    .query_map(params![crate::description::HOST, account, id], |row| {
                        Ok((ContentId(row.get(0)?), row.get::<_, Option<String>>(1)?))
                    })?
                    .map(|row| {
                        let (id, json) = row?;

                        Ok((
                            id,
                            json.map(|json| serde_json::from_str(&json))
                                .transpose()
                                .map_err(|error| Error::Cache(error.to_string()))?,
                        ))
                    })
                    .collect::<Result<_>>()?
            } else {
                HashMap::new()
            };

        rows.into_iter()
            .map(|row| {
                let mut item = row.into_item()?;

                if let ItemContent::Issue { id, .. } = &item.content
                    && let Some(content) = shared.get(id)
                {
                    item.content = content.clone().unwrap_or(ItemContent::Redacted);
                }

                Ok(item)
            })
            .collect()
    }
}

mod comments;
mod repositories;
mod repository_issues;

fn has_sub_issue_change(conn: &Connection, account: &UserId, parent: &ContentId) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2
         AND project_id IS NULL AND status IN ('pending', 'in_flight')
         AND json_extract(intent, '$.type') = 'change_sub_issue')",
        params![account.as_str(), parent.as_str()],
        |row| row.get(0),
    )?)
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let version = |conn: &Connection| -> Result<usize> {
        let version: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;

        Ok(version as usize)
    };

    if version(conn)? >= MIGRATIONS.len() {
        return Ok(());
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    // Another process may have migrated while this one waited for the lock.
    for (sql, next) in MIGRATIONS.iter().zip(1u32..).skip(version(&tx)?) {
        // Development builds shipped two versions of schema 4, with and without complete.
        let already_complete = next == 5
            && tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('issue') WHERE name = 'complete')",
                [],
                |row| row.get::<_, bool>(0),
            )?;

        if !already_complete {
            tx.execute_batch(sql)?;
        }

        tx.pragma_update(None, "user_version", next)?;
    }

    tx.commit()?;

    Ok(())
}

/// The `kv` key holding the item IDs the last sync of `project` changed.
fn changed_key(project: &ProjectId) -> String {
    format!("changed:{project}")
}

fn set_kv(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO kv (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;

    Ok(())
}

fn write_meta(tx: &Transaction, meta: &ProjectMeta) -> Result<()> {
    let project = meta.id.as_str();
    let mut field = tx.prepare_cached(
        "INSERT INTO field (id, project_id, name, data_type, position, is_issue_field) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    let mut option = tx.prepare_cached(
        "INSERT INTO field_option (field_id, id, name, color, position) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;

    for (position, f) in (0u32..).zip(&meta.fields) {
        field.execute(params![
            f.id.as_str(),
            project,
            f.name,
            f.data_type,
            position,
            f.is_issue_field
        ])?;

        for (position, o) in (0u32..).zip(f.options.iter().flatten()) {
            option.execute(params![
                f.id.as_str(),
                o.id.as_str(),
                o.name,
                o.color,
                position
            ])?;
        }
    }

    let mut view = tx.prepare_cached(
        "INSERT INTO view (id, project_id, number, name, layout, filter, column_field_id, manual_order)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;

    for v in &meta.views {
        let layout = match v.layout {
            ViewLayout::Board => "BOARD_LAYOUT",
            ViewLayout::Table => "TABLE_LAYOUT",
            ViewLayout::Roadmap => "ROADMAP_LAYOUT",
        };
        // The foreign key needs a field the fetch returned.
        let group_by = v
            .group_by
            .as_ref()
            .filter(|id| meta.fields.iter().any(|f| &f.id == *id))
            .map(FieldId::as_str);

        view.execute(params![
            v.id.as_str(),
            project,
            v.number,
            v.name,
            layout,
            v.filter,
            group_by,
            v.manual_order
        ])?;
    }

    Ok(())
}

fn write_items(tx: &Transaction, meta: &ProjectMeta, items: &[Item]) -> Result<()> {
    let mut item = tx.prepare_cached(&format!(
        "INSERT INTO item (id, project_id, position, kind, content_id, title, number, url, repo,
                           state, is_draft_pr, is_archived, updated_at, details, draft_body, synced_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, {NOW})"
    ))?;
    let mut value = tx.prepare_cached(
        "INSERT INTO item_field_value (item_id, field_id, option_id) VALUES (?1, ?2, ?3)",
    )?;
    let mut user = tx.prepare_cached(
        "INSERT INTO gh_user (id, login, avatar_url) VALUES (?1, ?2, ?3)
         ON CONFLICT (id) DO UPDATE SET login = excluded.login, avatar_url = excluded.avatar_url",
    )?;
    let mut assignee =
        tx.prepare_cached("INSERT INTO item_assignee (item_id, user_id) VALUES (?1, ?2)")?;
    let mut label = tx.prepare_cached(
        "INSERT INTO item_label (item_id, name, color, label_id) VALUES (?1, ?2, ?3, ?4)",
    )?;

    for (position, i) in (0u32..).zip(items) {
        let id = i.id.as_str();
        let (kind, content_id, number, url, repo, state, is_draft, assignees, labels) =
            match &i.content {
                ItemContent::Draft { id, assignees, .. } => (
                    "DRAFT_ISSUE",
                    Some(id),
                    None,
                    None,
                    None,
                    None,
                    false,
                    &assignees[..],
                    &[][..],
                ),
                ItemContent::Issue {
                    id,
                    number,
                    url,
                    repo,
                    state,
                    assignees,
                    labels,
                    ..
                } => (
                    "ISSUE",
                    Some(id),
                    Some(number),
                    Some(url),
                    Some(repo),
                    Some(match state {
                        IssueState::Open => "OPEN",
                        IssueState::Closed => "CLOSED",
                    }),
                    false,
                    &assignees[..],
                    &labels[..],
                ),
                ItemContent::PullRequest {
                    id,
                    number,
                    url,
                    repo,
                    state,
                    is_draft,
                    assignees,
                    labels,
                    ..
                } => (
                    "PULL_REQUEST",
                    Some(id),
                    Some(number),
                    Some(url),
                    Some(repo),
                    Some(match state {
                        PullRequestState::Open => "OPEN",
                        PullRequestState::Closed => "CLOSED",
                        PullRequestState::Merged => "MERGED",
                    }),
                    *is_draft,
                    &assignees[..],
                    &labels[..],
                ),
                ItemContent::Redacted => (
                    "REDACTED",
                    None,
                    None,
                    None,
                    None,
                    None,
                    false,
                    &[][..],
                    &[][..],
                ),
            };
        let title = match i.content {
            ItemContent::Redacted => "",
            ref content => content.title(),
        };

        item.execute(params![
            id,
            meta.id.as_str(),
            position,
            kind,
            content_id.map(ContentId::as_str),
            title,
            number,
            url,
            repo,
            state,
            is_draft,
            i.archived,
            i.updated_at,
            match &i.content {
                ItemContent::Issue { details, .. } | ItemContent::PullRequest { details, .. } =>
                    serde_json::to_string(details).map_err(|e| Error::Cache(e.to_string()))?,
                _ => "{}".to_owned(),
            },
            match &i.content {
                ItemContent::Draft { body, .. } => body.as_deref(),
                _ => None,
            },
        ])?;

        // ponytail: single-select values only, the only kind the domain carries. Text,
        // number, date and iteration values come with the phase that shows them.
        for (field, option) in &i.single_selects {
            if meta.fields.iter().any(|f| &f.id == field) {
                value.execute(params![id, field.as_str(), option.as_str()])?;
            }
        }

        for u in assignees {
            user.execute(params![u.id.as_str(), u.login, u.avatar_url])?;
            assignee.execute(params![id, u.id.as_str()])?;
        }

        for l in labels {
            label.execute(params![id, l.name, l.color, l.id])?;
        }
    }

    Ok(())
}

fn supersede_draft_fields(tx: &Transaction, seq: i64, status: &str) -> Result<()> {
    let older = tx
        .prepare_cached(
            "SELECT older.seq, older.intent, json_extract(newer.intent, '$.title') IS NOT NULL,
                    json_extract(newer.intent, '$.body') IS NOT NULL
             FROM pending_mutation AS newer JOIN pending_mutation AS older
               ON older.project_id = newer.project_id AND older.item_id = newer.item_id
               AND older.project_account_id IS newer.project_account_id
             WHERE newer.seq = ?1 AND json_extract(newer.intent, '$.type') = 'update_draft'
               AND older.seq < newer.seq AND older.status IN ('unknown', ?2)
               AND json_extract(older.intent, '$.type') = 'update_draft'",
        )?
        .query_map(params![seq, status], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
                row.get::<_, bool>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    for (seq, json, replaces_title, replaces_body) in older {
        let mut intent = decode_intent(&json)?;
        if let Intent::UpdateDraft { title, body, .. } = &mut intent {
            let removed_title = replaces_title && title.take().is_some();
            let removed_body = replaces_body && body.take().is_some();

            if title.is_none() && body.is_none() {
                tx.execute("DELETE FROM pending_mutation WHERE seq = ?1", [seq])?;
            } else if removed_title || removed_body {
                tx.execute(
                    "UPDATE pending_mutation SET intent = ?2 WHERE seq = ?1",
                    params![seq, encode_intent(&intent)],
                )?;
            }
        }
    }

    Ok(())
}

/// Counts one more sync for each acked row, and deletes those that reached `ACKED_SYNCS`
/// or that the snapshot reflects. An intent is reflected when replaying it changes nothing.
/// Older draft edits are superseded by field when the newer edit is acknowledged.
fn settle_acked(
    tx: &Transaction,
    project: &ProjectId,
    account: Option<&UserId>,
    server: Option<Board>,
) -> Result<()> {
    // A mapped move already verified its status. The next snapshot can include a workflow change.
    tx.execute(
        "DELETE FROM pending_mutation WHERE project_id = ?1 AND project_account_id IS ?2
         AND status = 'acked' AND issue_state_work IS NOT NULL",
        params![project.as_str(), account.map(UserId::as_str)],
    )?;
    let acked: Vec<(i64, String, i64)> = tx
        .prepare_cached(
            "SELECT seq, intent, acked_at_sync FROM pending_mutation
             WHERE project_id = ?1 AND project_account_id IS ?2 AND status = 'acked' ORDER BY seq",
        )?
        .query_map(
            params![project.as_str(), account.map(UserId::as_str)],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?
        .collect::<rusqlite::Result<_>>()?;
    let intents = acked
        .iter()
        .map(|(_, json, _)| decode_intent(json))
        .collect::<Result<Vec<_>>>()?;
    let reflected: Vec<bool> = intents
        .iter()
        .map(|intent| {
            server
                .as_ref()
                .is_some_and(|board| intent::apply(board.clone(), intent) == *board)
        })
        .collect();

    for (k, ((seq, _, syncs), intent)) in acked.iter().zip(&intents).enumerate() {
        let settled = reflected[k]
            || (!matches!(intent, Intent::UpdateDraft { .. })
                && (k + 1..intents.len()).any(|later| {
                    reflected[later]
                        && !matches!(intents[later], Intent::UpdateDraft { .. })
                        && intents[later].item_id() == intent.item_id()
                }));

        if settled || syncs + 1 >= ACKED_SYNCS {
            tx.execute("DELETE FROM pending_mutation WHERE seq = ?1", [seq])?;
        } else {
            tx.execute(
                "UPDATE pending_mutation SET acked_at_sync = ?2 WHERE seq = ?1",
                [*seq, syncs + 1],
            )?;
        }
    }

    // A draft a dead process left in flight: done when the snapshot shows it, else sent again.
    let unknown: Vec<(i64, String)> = tx
        .prepare_cached(
            "SELECT seq, intent FROM pending_mutation WHERE project_id = ?1 AND project_account_id IS ?2 AND status = 'unknown' AND json_extract(intent, '$.type') = 'create_draft'",
        )?
        .query_map(params![project.as_str(), account.map(UserId::as_str)], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;

    for (seq, json) in unknown {
        let intent = decode_intent(&json)?;
        let created = server
            .as_ref()
            .is_some_and(|board| intent::apply(board.clone(), &intent) == *board);

        tx.execute(
            if created {
                "DELETE FROM pending_mutation WHERE seq = ?1"
            } else {
                "UPDATE pending_mutation SET status = 'pending' WHERE seq = ?1"
            },
            [seq],
        )?;
    }

    Ok(())
}

fn encode_intent(intent: &Intent) -> String {
    serde_json::to_string(intent).expect("an intent serializes")
}

fn decode_intent(json: &str) -> Result<Intent> {
    serde_json::from_str(json).map_err(|e| Error::Cache(format!("bad intent {json}: {e}")))
}

struct ItemRow {
    id: String,
    kind: String,
    content_id: Option<String>,
    title: String,
    number: Option<u32>,
    url: Option<String>,
    repo: Option<String>,
    state: Option<String>,
    is_draft_pr: bool,
    archived: bool,
    updated_at: String,
    details: String,
    draft_body: Option<String>,
    single_selects: Vec<(FieldId, OptionId)>,
    assignees: Vec<User>,
    labels: Vec<Label>,
}

impl ItemRow {
    fn into_item(self) -> Result<Item> {
        let missing = |column: &str| Error::Cache(format!("item {} has no {column}", self.id));
        let content_id = || {
            self.content_id
                .clone()
                .map(ContentId)
                .ok_or_else(|| missing("content_id"))
        };
        let number = || self.number.ok_or_else(|| missing("number"));
        let url = || self.url.clone().ok_or_else(|| missing("url"));
        let repo = || self.repo.clone().ok_or_else(|| missing("repo"));
        let content = match self.kind.as_str() {
            "DRAFT_ISSUE" => ItemContent::Draft {
                id: content_id()?,
                title: self.title.clone(),
                body: self.draft_body,
                edit_error: None,
                assignees: self.assignees.clone(),
            },
            "ISSUE" => ItemContent::Issue {
                id: content_id()?,
                number: number()?,
                title: self.title.clone(),
                url: url()?,
                repo: repo()?,
                state: match self.state.as_deref() {
                    Some("CLOSED") => IssueState::Closed,
                    _ => IssueState::Open,
                },
                assignees: self.assignees.clone(),
                labels: self.labels.clone(),
                details: serde_json::from_str(&self.details)
                    .map_err(|e| Error::Cache(e.to_string()))?,
            },
            "PULL_REQUEST" => ItemContent::PullRequest {
                id: content_id()?,
                number: number()?,
                title: self.title.clone(),
                url: url()?,
                repo: repo()?,
                state: match self.state.as_deref() {
                    Some("CLOSED") => PullRequestState::Closed,
                    Some("MERGED") => PullRequestState::Merged,
                    _ => PullRequestState::Open,
                },
                is_draft: self.is_draft_pr,
                assignees: self.assignees.clone(),
                labels: self.labels.clone(),
                details: serde_json::from_str(&self.details)
                    .map_err(|e| Error::Cache(e.to_string()))?,
            },
            _ => ItemContent::Redacted,
        };

        Ok(Item {
            id: ItemId(self.id),
            archived: self.archived,
            updated_at: self.updated_at,
            single_selects: self.single_selects,
            content,
        })
    }
}

#[cfg(test)]
#[path = "cache.test.rs"]
mod tests;
