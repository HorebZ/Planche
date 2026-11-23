use std::future::Future;
use std::sync::{Arc, Mutex};

use crate::cache::Cache;
use crate::domain::{
    ContentId, Issue, IssueActivity, IssueDescription, IssueLoad, ItemContent, Label, UserId,
};
use crate::intent::Operation;
use crate::issue::labels::{IssueLabelCatalog, IssueLabelChange};
use crate::issue::{CommentSubmission, IssueIntent};
use crate::sync::Remote;
use crate::{Error, Result};

pub const HOST: &str = "github.com";

#[derive(Default)]
pub struct Descriptions {
    account: Mutex<Option<Arc<UserId>>>,
}

impl Descriptions {
    pub async fn resolve_issue(
        &self,
        account: &UserId,
        fetch: impl Future<Output = Result<Option<ContentId>>>,
    ) -> Result<Option<ContentId>> {
        match self.read_for_account(account, fetch).await {
            Err(error) if access_denied(&error) => Ok(None),
            result => result,
        }
    }

    pub async fn read_for_account<T>(
        &self,
        account: &UserId,
        fetch: impl Future<Output = Result<T>>,
    ) -> Result<T> {
        let session = self
            .account
            .lock()
            .expect("description session")
            .as_ref()
            .filter(|id| id.as_ref() == account)
            .cloned()
            .ok_or(Error::NotSignedIn)?;

        let result = fetch.await;
        let current = self.account.lock().expect("description session");
        if !current.as_ref().is_some_and(|id| Arc::ptr_eq(id, &session)) {
            return Err(Error::NotSignedIn);
        }

        result
    }

    pub fn cached_activity(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        content: &ContentId,
    ) -> Result<Option<IssueActivity>> {
        let current = self.account.lock().expect("description session");

        if current.as_deref() != Some(account) {
            return Err(Error::NotSignedIn);
        }

        cache
            .lock()
            .expect("cache lock")
            .issue_activity(HOST, account, content)
    }

    pub async fn refresh_activity(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        content: &ContentId,
        fetch: impl Future<Output = Result<Option<IssueActivity>>>,
    ) -> Result<Option<IssueActivity>> {
        let (session, revision) = {
            let current = self.account.lock().expect("description session");
            let session = current
                .as_ref()
                .filter(|id| id.as_ref() == account)
                .ok_or(Error::NotSignedIn)?;
            let revision = cache
                .lock()
                .expect("cache lock")
                .begin_activity(HOST, account, content)?;

            (session.clone(), revision)
        };
        let result = fetch.await;
        let current = self.account.lock().expect("description session");

        if !current.as_ref().is_some_and(|id| Arc::ptr_eq(id, &session)) {
            return Err(Error::NotSignedIn);
        }

        let activity = match result {
            Ok(activity) => activity,
            Err(error) if access_denied(&error) => None,
            Err(error) => return Err(error),
        };

        cache.lock().expect("cache lock").finish_activity(
            HOST,
            account,
            content,
            revision,
            activity.as_ref(),
        )
    }

    pub fn unlock(&self, account: UserId) {
        *self.account.lock().expect("description session") = Some(Arc::new(account));
    }

    pub fn lock(&self) {
        *self.account.lock().expect("description session") = None;
    }

    pub fn cached(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        content: &ContentId,
    ) -> Result<Option<IssueDescription>> {
        let current = self.account.lock().expect("description session");

        if current.as_deref() != Some(account) {
            return Err(Error::NotSignedIn);
        }

        cache
            .lock()
            .expect("cache lock")
            .issue_description(HOST, account, content)
    }

    pub async fn refresh(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        content: &ContentId,
        fetch: impl Future<Output = Result<Option<String>>>,
    ) -> Result<Option<IssueDescription>> {
        let (session, revision) = {
            let current = self.account.lock().expect("description session");
            let session = current
                .as_ref()
                .filter(|id| id.as_ref() == account)
                .ok_or(Error::NotSignedIn)?;
            let revision = cache
                .lock()
                .expect("cache lock")
                .begin_description(HOST, account, content)?;

            (session.clone(), revision)
        };
        let result = fetch.await;
        let current = self.account.lock().expect("description session");

        if !current.as_ref().is_some_and(|id| Arc::ptr_eq(id, &session)) {
            return Err(Error::NotSignedIn);
        }

        let body = match result {
            Ok(body) => body,
            Err(error) if access_denied(&error) => None,
            Err(error) => return Err(error),
        };

        cache.lock().expect("cache lock").finish_description(
            HOST,
            account,
            content,
            revision,
            body.as_deref(),
        )
    }

    pub fn cached_issue(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        content: &ContentId,
    ) -> Result<Option<Issue>> {
        let current = self.account.lock().expect("description session");

        if current.as_deref() != Some(account) {
            return Err(Error::NotSignedIn);
        }

        cache
            .lock()
            .expect("cache lock")
            .issue(HOST, account, content)
    }

    pub async fn refresh_issue(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        content: &ContentId,
        fetch: impl Future<Output = Result<Option<(Issue, String)>>>,
    ) -> Result<IssueLoad> {
        let (session, revision) = {
            let current = self.account.lock().expect("description session");
            let session = current
                .as_ref()
                .filter(|id| id.as_ref() == account)
                .ok_or(Error::NotSignedIn)?;
            let revision = cache
                .lock()
                .expect("cache lock")
                .begin_issue(HOST, account, content)?;

            (session.clone(), revision)
        };
        let result = fetch.await;
        let current = self.account.lock().expect("description session");

        if !current.as_ref().is_some_and(|id| Arc::ptr_eq(id, &session)) {
            return Err(Error::NotSignedIn);
        }

        let mut cache = cache.lock().expect("cache lock");
        let result = match result {
            Ok(issue) => issue,
            Err(Error::Network(_)) => {
                return Ok(IssueLoad::Offline {
                    issue: cache.issue(HOST, account, content)?,
                });
            }
            Err(error) if access_denied(&error) => None,
            Err(error) => return Err(error),
        };
        let issue = cache.finish_issue(
            HOST,
            account,
            content,
            revision,
            result.as_ref().map(|(issue, body)| (issue, body.as_str())),
        )?;

        Ok(match issue {
            Some(issue) => IssueLoad::Ready { issue },
            None => IssueLoad::Unavailable,
        })
    }

    pub async fn refresh_issue_label_catalog(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        content: &ContentId,
        fetch: impl Future<Output = Result<Option<(bool, Vec<Label>)>>>,
    ) -> Result<IssueLabelCatalog> {
        let (session, revision) = {
            let current = self.account.lock().expect("description session");
            let session = current
                .as_ref()
                .filter(|id| id.as_ref() == account)
                .cloned()
                .ok_or(Error::NotSignedIn)?;
            let mut cache = cache.lock().expect("cache lock");
            let Some(issue) = cache.issue(HOST, account, content)? else {
                return Ok(IssueLabelCatalog::Unavailable);
            };
            if !issue
                .permissions
                .is_some_and(|permissions| permissions.label)
            {
                return Ok(IssueLabelCatalog::ReadOnly);
            }
            (session, cache.begin_issue_label_catalog(account, content)?)
        };

        let result = match fetch.await {
            Err(error) if access_denied(&error) => None,
            result => result?,
        };

        self.in_session(cache, &session, |cache| {
            cache.finish_issue_label_catalog(account, content, revision, result)
        })
    }

    pub fn enqueue_issue(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        intent: &IssueIntent,
    ) -> Result<i64> {
        let current = self.account.lock().expect("description session");

        if current.as_deref() != Some(account) {
            return Err(Error::NotSignedIn);
        }

        let mut cache = cache.lock().expect("cache lock");
        let issue = cache
            .issue(HOST, account, intent.content_id())?
            .ok_or(Error::Http(404))?;

        if !issue.permissions.is_some_and(|permissions| match intent {
            IssueIntent::SetAssignees { .. } => permissions.assign,
            // Organization fields require GitHub's metadata permission, checked against the live field.
            IssueIntent::SetOrganizationPriority { .. } | IssueIntent::ChangeDependency { .. } => {
                true
            }
            IssueIntent::EditLabels { .. } => permissions.label,
            IssueIntent::SetState { target, .. } => match &issue.content {
                ItemContent::Issue { state, .. } if *state != target.state() => {
                    match target.state() {
                        crate::domain::IssueState::Open => permissions.reopen,
                        crate::domain::IssueState::Closed => permissions.close,
                    }
                }
                _ => false,
            },
            IssueIntent::AddComment { .. } => permissions.comment,
            IssueIntent::UpdateBody { .. } => permissions.update,
            IssueIntent::ChangeSubIssue { .. } => permissions.update,
            IssueIntent::DeleteIssue { .. } => permissions.delete,
            IssueIntent::Publish { .. } => false,
        }) {
            return Err(Error::Http(403));
        }

        if let IssueIntent::EditLabels {
            content_id,
            add,
            remove,
        } = intent
        {
            let ItemContent::Issue { labels, .. } = &issue.content else {
                return Err(Error::Http(404));
            };
            cache.validate_label_edit(account, content_id, labels, add, remove)?;
        }
        if let IssueIntent::ChangeSubIssue { content_id, change } = intent {
            change.validate(content_id)?;
        }
        if let IssueIntent::DeleteIssue {
            confirmation,
            probe,
            ..
        } = intent
            && (probe.is_some() || !confirmation.matches(&issue.content))
        {
            return Err(Error::IssueDeletion(
                "Refresh the issue and confirm its deletion again.".into(),
            ));
        }

        cache.enqueue_issue(account, intent)
    }

    pub fn comments(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        content: &ContentId,
    ) -> Result<Vec<CommentSubmission>> {
        let current = self.account.lock().expect("description session");

        if current.as_deref() != Some(account) {
            return Err(Error::NotSignedIn);
        }

        cache.lock().expect("cache lock").comments(account, content)
    }

    fn in_session<T>(
        &self,
        cache: &Mutex<Cache>,
        session: &Arc<UserId>,
        action: impl FnOnce(&mut Cache) -> Result<T>,
    ) -> Result<T> {
        let current = self.account.lock().expect("description session");

        if !current.as_ref().is_some_and(|id| Arc::ptr_eq(id, session)) {
            return Err(Error::NotSignedIn);
        }

        action(&mut cache.lock().expect("cache lock"))
    }

    /// The caller binds `remote` to this account. Never hold the cache across a network call.
    pub async fn flush_issues(
        &self,
        cache: &Mutex<Cache>,
        account: &UserId,
        remote: &impl Remote,
        mut changed: impl FnMut(crate::issue::IssueChange),
    ) -> Result<()> {
        let session = self
            .account
            .lock()
            .expect("description session")
            .as_ref()
            .filter(|id| id.as_ref() == account)
            .cloned()
            .ok_or(Error::NotSignedIn)?;

        'queue: loop {
            let mutation = {
                let current = self.account.lock().expect("description session");

                if !current.as_ref().is_some_and(|id| Arc::ptr_eq(id, &session)) {
                    return Err(Error::NotSignedIn);
                }

                cache.lock().expect("cache lock").claim_issue(account)?
            };
            let Some(mutation) = mutation else {
                return Ok(());
            };
            if let IssueIntent::EditLabels { content_id, .. } = &mutation.intent {
                let start =
                    self.in_session(cache, &session, |cache| cache.label_step(mutation.seq))?;
                let result = crate::sync::issue_labels::edit(
                    remote,
                    account,
                    content_id,
                    mutation.intent.to_operations(),
                    start,
                    |step| {
                        self.in_session(cache, &session, |cache| {
                            cache.remember_label_step(mutation.seq, step)
                        })
                    },
                )
                .await;

                let (labels, error) = self.in_session(cache, &session, |cache| match result {
                    Err(error) if error.is_transient() => {
                        cache.release(mutation.seq, &error.to_string())?;
                        Err(error)
                    }
                    Err(error) => {
                        cache.remove(mutation.seq)?;
                        Ok((IssueLabelChange::Updated, Some(error)))
                    }
                    Ok(result) => match result.observed {
                        None => {
                            cache.invalidate_issue(HOST, account, content_id)?;
                            Ok((
                                IssueLabelChange::Unavailable,
                                Some(Error::IssueLabels(
                                    "This issue is no longer accessible.".into(),
                                )),
                            ))
                        }
                        Some((false, labels)) => {
                            cache.finish_label_edit(mutation.seq, account, content_id, &labels)?;
                            cache.label_access_lost(account, content_id)?;
                            Ok((
                                IssueLabelChange::ReadOnly,
                                Some(Error::IssueLabels(
                                    "You no longer have permission to change this issue's labels."
                                        .into(),
                                )),
                            ))
                        }
                        Some((true, labels)) => {
                            cache.finish_label_edit(mutation.seq, account, content_id, &labels)?;
                            Ok((IssueLabelChange::Updated, result.failure))
                        }
                    },
                })?;
                changed(crate::issue::IssueChange {
                    dependencies_changed: false,
                    labels: Some(labels),
                    state_changed: false,
                    account: account.clone(),
                    content: content_id.clone(),
                    error: error.map(|error| error.to_string()),
                    sub_issues_changed: false,
                    deleted: None,
                });
                continue 'queue;
            }

            let mut failure = None;
            let mut comment = None;

            for operation in mutation.intent.to_operations() {
                {
                    let current = self.account.lock().expect("description session");

                    if !current.as_ref().is_some_and(|id| Arc::ptr_eq(id, &session)) {
                        return Err(Error::NotSignedIn);
                    }
                }

                if let Operation::ChangeIssueDependency { content, change } = &operation {
                    let result = remote.change_dependency(account, content, change).await;
                    let error = self.in_session(cache, &session, |cache| match result {
                        Ok(counts) => {
                            cache.finish_dependency_change(mutation.seq, account, counts)?;
                            Ok(None)
                        }
                        Err(error) if error.is_transient() => {
                            cache.release(mutation.seq, &error.to_string())?;
                            Err(error)
                        }
                        Err(error) => {
                            cache.remove(mutation.seq)?;
                            Ok(Some(error.to_string()))
                        }
                    })?;
                    changed(crate::issue::IssueChange {
                        dependencies_changed: true,
                        labels: None,
                        state_changed: false,
                        account: account.clone(),
                        content: content.clone(),
                        error,
                        sub_issues_changed: false,
                        deleted: None,
                    });
                    continue 'queue;
                }

                if let Operation::PublishIssue { action } = &operation {
                    let project = self.in_session(cache, &session, |cache| {
                        action
                            .project()
                            .map(|id| cache.meta(id))
                            .transpose()
                            .map(Option::flatten)
                    })?;
                    let outcome = remote
                        .publish_issue(account, action, project.as_ref())
                        .await;

                    self.in_session(cache, &session, |cache| {
                        cache.finish_publication(mutation.seq, &outcome)
                    })?;
                    changed(crate::issue::IssueChange {
                        dependencies_changed: false,
                        labels: None,
                        state_changed: false,
                        account: account.clone(),
                        content: mutation.intent.content_id().clone(),
                        error: None,
                        deleted: None,
                        sub_issues_changed: matches!(
                            (action, &outcome),
                            (
                                crate::issue::publication::Publication::Create {
                                    parent_id: Some(_),
                                    ..
                                },
                                crate::issue::publication::PublicationOutcome::Published { .. }
                            )
                        ),
                    });
                    continue 'queue;
                }

                if matches!(operation, Operation::SetIssueState { .. }) {
                    use crate::sync::issue_state::{apply, observe};
                    let mut work = self
                        .in_session(cache, &session, |cache| cache.state_work(mutation.seq))?
                        .ok_or_else(|| Error::Cache("missing issue state work".into()))?;
                    let result = match observe(remote, account, &work).await {
                        Ok(current) => {
                            apply(remote, account, &mut work, current, |work, observed| {
                                self.in_session(cache, &session, |cache| {
                                    cache.save_observed_issue_state(
                                        account,
                                        &work.content,
                                        observed,
                                    )?;
                                    cache.remember_state_work(mutation.seq, work)
                                })
                            })
                            .await
                        }
                        Err(error) => Err(error),
                    };

                    self.in_session(cache, &session, |cache| match &result {
                        Err(error) if error.is_transient() => {
                            cache.release(mutation.seq, &error.to_string())
                        }
                        _ => cache.remove(mutation.seq),
                    })?;
                    if result.as_ref().is_err_and(Error::is_transient) {
                        return result;
                    }
                    changed(crate::issue::IssueChange {
                        dependencies_changed: false,
                        labels: None,
                        account: account.clone(),
                        content: work.content,
                        error: result.err().map(|error| error.to_string()),
                        sub_issues_changed: false,
                        deleted: None,
                        state_changed: true,
                    });
                    continue 'queue;
                }

                if let Operation::DeleteIssue {
                    content,
                    confirmation,
                    probe,
                } = &operation
                {
                    let result = crate::sync::deletion::delete_issue(
                        remote,
                        account,
                        content,
                        confirmation,
                        probe.as_ref(),
                        |probe| {
                            let mut checkpoint = mutation.clone();
                            if let IssueIntent::DeleteIssue { probe: saved, .. } =
                                &mut checkpoint.intent
                            {
                                *saved = Some(probe.clone());
                            }
                            self.in_session(cache, &session, |cache| {
                                cache.remember_issue_deletion(&checkpoint)
                            })
                        },
                    )
                    .await;

                    let deleted = self.in_session(cache, &session, |cache| match &result {
                        Ok(()) => cache.finish_issue_deletion(content).map(Some),
                        Err(error) if error.is_transient() => cache
                            .release(mutation.seq, &error.to_string())
                            .map(|()| None),
                        Err(_) => cache.remove(mutation.seq).map(|()| None),
                    })?;
                    if result.as_ref().is_err_and(Error::is_transient) {
                        return result;
                    }

                    changed(crate::issue::IssueChange {
                        dependencies_changed: false,
                        labels: None,
                        state_changed: false,
                        account: account.clone(),
                        content: content.clone(),
                        deleted,
                        sub_issues_changed: result.is_ok(),
                        error: result.err().map(|error| error.to_string()),
                    });
                    continue 'queue;
                }

                let result = if let Operation::SetOrganizationPriority { content, field, to } =
                    &operation
                {
                    match remote.organization_priority(account, content).await {
                        Ok(Some(source)) => match source.validate(field, to.as_ref()) {
                            Ok(current) if current.selected == *to => Ok(()),
                            Ok(_) => {
                                self.in_session(cache, &session, |_| Ok(()))?;
                                remote.execute(&operation).await.map(|_| ())
                            }
                            Err(error) => Err(error),
                        },
                        Ok(None) => Err(Error::IssuePriority(
                            "No organization priority fields are available for this issue.".into(),
                        )),
                        Err(error) => Err(error),
                    }
                } else if let Operation::AddComment {
                    content_id,
                    request_id,
                    body,
                } = &operation
                {
                    match remote.find_comment(account, content_id, request_id).await {
                        Ok(Some(entry)) => {
                            comment = Some(entry);
                            Ok(())
                        }
                        Ok(None) => {
                            let uncertain = self.in_session(cache, &session, |cache| {
                                cache.comment_uncertain(account, request_id)
                            })?;

                            if uncertain {
                                Err(Error::InvalidComment("Publication could not be confirmed. Check GitHub before retrying.".into()))
                            } else {
                                self.in_session(cache, &session, |cache| {
                                    cache.mark_comment_uncertain(account, request_id)
                                })?;

                                match remote.post_comment(content_id, request_id, body).await {
                                    Ok(entry) => {
                                        comment = Some(entry);
                                        Ok(())
                                    }
                                    Err(error) => Err(error),
                                }
                            }
                        }
                        Err(error) => Err(error),
                    }
                } else {
                    remote.execute(&operation).await.map(|_| ())
                };

                if let Err(error) = result {
                    failure = Some(error);
                    break;
                }
            }

            let current = self.account.lock().expect("description session");

            if !current.as_ref().is_some_and(|id| Arc::ptr_eq(id, &session)) {
                return Err(Error::NotSignedIn);
            }

            let mut cache = cache.lock().expect("cache lock");
            let sub_issues_changed = matches!(mutation.intent, IssueIntent::ChangeSubIssue { .. });

            match &failure {
                _ if sub_issues_changed => cache.remove(mutation.seq)?,
                None if matches!(mutation.intent, IssueIntent::SetOrganizationPriority { .. }) => {
                    cache.remove(mutation.seq)?
                }
                None if comment.is_some() => {
                    cache.finish_comment(mutation.seq, comment.as_ref(), None)?
                }
                None => cache.ack(mutation.seq)?,
                Some(error) if error.is_transient() || matches!(error, Error::NotSignedIn) => {
                    cache.release(mutation.seq, &error.to_string())?;
                    if matches!(mutation.intent, IssueIntent::AddComment { .. }) {
                        changed(crate::issue::IssueChange {
                            dependencies_changed: false,
                            labels: None,
                            state_changed: false,
                            account: account.clone(),
                            content: mutation.intent.content_id().clone(),
                            error: None,
                            sub_issues_changed: false,
                            deleted: None,
                        });
                    }

                    return Err(failure.expect("transient failure"));
                }
                Some(error) if matches!(mutation.intent, IssueIntent::AddComment { .. }) => {
                    cache.finish_comment(mutation.seq, None, Some(&error.to_string()))?
                }
                Some(error) if matches!(mutation.intent, IssueIntent::UpdateBody { .. }) => {
                    cache.fail_issue_body(mutation.seq, &error.to_string())?
                }
                Some(_) => cache.remove(mutation.seq)?,
            }

            drop(cache);
            changed(crate::issue::IssueChange {
                dependencies_changed: false,
                labels: None,
                state_changed: false,
                account: account.clone(),
                content: mutation.intent.content_id().clone(),
                error: failure.map(|error| error.to_string()),
                sub_issues_changed,
                deleted: None,
            });
        }
    }
}

pub(crate) fn access_denied(error: &Error) -> bool {
    match error {
        Error::Unauthorized | Error::Http(403 | 404) => true,
        Error::GitHub(errors) => errors
            .iter()
            .any(|error| error.is_access_denied() || error.kind.as_deref() == Some("NOT_FOUND")),
        _ => false,
    }
}

#[cfg(test)]
#[path = "description.test.rs"]
mod tests;

#[cfg(test)]
#[path = "activity.test.rs"]
mod activity_tests;
