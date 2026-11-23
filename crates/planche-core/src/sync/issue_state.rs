use crate::cache::{Cache, Mutation};
use crate::domain::{Board, UserId};
use crate::intent::{Intent, to_operations};
use crate::issue::state::{ObservedIssueState, StateWork};
use crate::{Error, Result};

use super::Remote;

pub(crate) async fn observe(
    remote: &impl Remote,
    account: &UserId,
    work: &StateWork,
) -> Result<ObservedIssueState> {
    remote.issue_state(account, &work.content).await
}

pub(crate) async fn apply(
    remote: &impl Remote,
    account: &UserId,
    work: &mut StateWork,
    current: ObservedIssueState,
    mut remember: impl FnMut(&StateWork, &ObservedIssueState) -> Result<()>,
) -> Result<()> {
    remember(work, &current)?;
    if work.target.matches(&current) {
        return Ok(());
    }
    if work.sent {
        return Err(Error::IssueState("GitHub did not confirm the requested issue state. Review the current state before trying again.".into()));
    }
    if current.state != work.expected
        || work
            .baseline
            .as_ref()
            .is_some_and(|baseline| !baseline.same_state(&current))
    {
        return Err(Error::IssueState(
            "The issue state changed on GitHub. Review it before trying again.".into(),
        ));
    }

    // Once a request could have reached GitHub, subsequent attempts only read.
    work.sent = true;
    remember(work, &current)?;
    let result = remote
        .set_issue_state(&work.content, work.target, &current)
        .await;
    let observed = observe(remote, account, work).await?;
    remember(work, &observed)?;
    if work.target.matches(&observed) {
        return Ok(());
    }
    if let Err(error) = result
        && !error.is_transient()
    {
        return Err(error);
    }
    Err(Error::IssueState("GitHub did not confirm the requested issue state. Review the current state before trying again.".into()))
}

pub(crate) async fn mapped_move(
    cache: &mut Cache,
    remote: &impl Remote,
    account: &UserId,
    mutation: &Mutation,
    board: &Board,
    work: &mut StateWork,
) -> Result<()> {
    let Intent::MoveCard {
        project_id,
        field_id,
        item_id,
        to: Some(option_id),
        ..
    } = &mutation.intent
    else {
        return Err(Error::IssueState("The mapped move is invalid.".into()));
    };

    let mapping = cache.issue_status_mappings(account, project_id, None)?;
    if !mapping.iter().any(|mapping| {
        &mapping.field_id == field_id
            && &mapping.option_id == option_id
            && mapping.target == work.target
    }) {
        return Err(Error::IssueState("The destination's issue state mapping changed. Move the card again to use the new settings.".into()));
    }

    if work.baseline.is_none() {
        let current = observe(remote, account, work).await?;
        cache.save_observed_issue_state(account, &work.content, &current)?;
        if current.state != work.expected && !work.target.matches(&current) {
            return Err(Error::IssueState(
                "The issue state changed on GitHub. Review it before moving the card again.".into(),
            ));
        }
        if !work.target.matches(&current)
            && !match (work.target.state(), current.state) {
                (crate::domain::IssueState::Open, _) => current.can_reopen,
                (_, crate::domain::IssueState::Open) => current.can_close,
                _ => current.can_update,
            }
        {
            return Err(Error::Http(403));
        }

        work.baseline = Some(current);
        cache.remember_state_work(mutation.seq, work)?;
    }

    let operations = to_operations(&mutation.intent, board)?;
    let status_checked = work.project_steps == 0 && operations.len() == 1;
    if work.project_steps == 0 {
        if !work.project_sent {
            work.project_sent = true;
            cache.remember_state_work(mutation.seq, work)?;
            remote.execute(&operations[0]).await?;
        }
        if remote
            .mapped_project_status(project_id, item_id, field_id)
            .await?
            .as_ref()
            != Some(option_id)
        {
            return Err(Error::IssueState("GitHub did not retain the selected Project status. Review the card before trying again.".into()));
        }
        work.project_steps = 1;
        cache.remember_state_work(mutation.seq, work)?;
    }

    for operation in operations.iter().skip(work.project_steps) {
        remote.execute(operation).await?;
        work.project_steps += 1;
        cache.remember_state_work(mutation.seq, work)?;
    }

    if !status_checked
        && remote
            .mapped_project_status(project_id, item_id, field_id)
            .await?
            .as_ref()
            != Some(option_id)
    {
        return Err(Error::IssueState(
            "The Project status changed on GitHub. Review the card before trying again.".into(),
        ));
    }
    let current = observe(remote, account, work).await?;
    apply(remote, account, work, current, move |work, observed| {
        cache.save_observed_issue_state(account, &work.content, observed)?;
        cache.remember_state_work(mutation.seq, work)
    })
    .await
}

#[cfg(test)]
#[path = "issue_state.test.rs"]
mod tests;
