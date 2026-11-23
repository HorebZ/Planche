//! Issue actions address GitHub content directly; Project intents keep their original format.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Notify, oneshot};
use tokio::task::JoinHandle;

use crate::Error;
use crate::cache::Cache;
use crate::description::Descriptions;
use crate::domain::{ActivityEntry, ContentId, ItemContent, ItemId, User, UserId};
use crate::intent::Operation;
use crate::sync::Remote;

#[path = "issue.publication.rs"]
pub mod publication;
use publication::Publication;

#[path = "issue.sub_issues.rs"]
pub mod sub_issues;
use sub_issues::SubIssueChange;

#[path = "issue.deletion.rs"]
pub mod deletion;
use deletion::{IssueDeletionConfirmation, IssueDeletionProbe};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct IssueChange {
    pub dependencies_changed: bool,
    pub labels: Option<labels::IssueLabelChange>,
    pub state_changed: bool,
    pub account: UserId,
    pub content: ContentId,
    pub error: Option<String>,
    pub sub_issues_changed: bool,
    pub deleted: Option<Vec<ItemId>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct CommentSubmission {
    pub request_id: String,
    pub body: String,
    pub status: CommentStatus,
    pub error: Option<String>,
    pub entry: Option<ActivityEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum CommentStatus {
    Queued,
    Uncertain,
    Sent,
    Failed,
}

pub(crate) fn comment_marker(request_id: &str) -> String {
    format!("<!-- planche-comment:{request_id} -->")
}

pub struct IssueSender {
    wake: Arc<Notify>,
    stop: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<()>>,
}

impl IssueSender {
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    /// An update waits for the current send before replacing the application.
    pub async fn shutdown(mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }

        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}

impl Drop for IssueSender {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

/// The shell supplies the authenticated account's remote; no Project needs to be open.
pub fn spawn(
    cache: Arc<Mutex<Cache>>,
    session: Arc<Descriptions>,
    account: UserId,
    remote: impl Remote,
    mut changed: impl FnMut(IssueChange) + Send + 'static,
) -> IssueSender {
    let wake = Arc::new(Notify::new());
    let notified = wake.clone();
    let (stop, mut stopping) = oneshot::channel();
    let task = tokio::spawn(async move {
        let mut failures = 0u32;
        let mut delay = Duration::ZERO;

        loop {
            tokio::select! {
                biased;
                _ = &mut stopping => return,
                _ = tokio::time::sleep(delay) => {},
                _ = notified.notified(), if failures == 0 => {},
            }

            match session
                .flush_issues(&cache, &account, &remote, &mut changed)
                .await
            {
                Ok(()) => {
                    failures = 0;
                    delay = Duration::from_secs(1);
                }
                Err(Error::NotSignedIn) => return,
                Err(error) => {
                    failures += 1;
                    delay = Duration::from_secs(1 << failures.min(6));

                    if let Error::RateLimited { retry_after_secs } = error {
                        delay = delay.max(Duration::from_secs(retry_after_secs));
                    }
                }
            }
        }
    });

    IssueSender {
        wake,
        stop: Some(stop),
        task: Some(task),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IssueIntent {
    ChangeDependency {
        content_id: ContentId,
        change: dependencies::DependencyChange,
    },
    SetOrganizationPriority {
        content_id: ContentId,
        field_id: crate::domain::FieldId,
        to: Option<crate::domain::OptionId>,
    },
    EditLabels {
        content_id: ContentId,
        add: Vec<crate::domain::Label>,
        remove: Vec<String>,
    },
    SetState {
        content_id: ContentId,
        target: state::IssueStateTarget,
    },
    UpdateBody {
        content_id: ContentId,
        body: String,
    },
    AddComment {
        content_id: ContentId,
        request_id: String,
        body: String,
    },
    SetAssignees {
        content_id: ContentId,
        add: Vec<User>,
        remove: Vec<User>,
    },
    Publish {
        content_id: ContentId,
        action: Publication,
    },
    ChangeSubIssue {
        content_id: ContentId,
        change: SubIssueChange,
    },
    DeleteIssue {
        content_id: ContentId,
        confirmation: IssueDeletionConfirmation,
        #[serde(default)]
        probe: Option<IssueDeletionProbe>,
    },
}

#[path = "issue.state.rs"]
pub mod state;

#[path = "issue.dependencies.rs"]
pub mod dependencies;
#[path = "issue.labels.rs"]
pub mod labels;
#[path = "issue.priority.rs"]
pub mod priority;

impl IssueIntent {
    pub fn content_id(&self) -> &ContentId {
        match self {
            Self::ChangeDependency { content_id, .. }
            | Self::SetOrganizationPriority { content_id, .. }
            | Self::EditLabels { content_id, .. }
            | Self::SetState { content_id, .. }
            | Self::SetAssignees { content_id, .. }
            | Self::Publish { content_id, .. }
            | Self::ChangeSubIssue { content_id, .. }
            | Self::DeleteIssue { content_id, .. }
            | Self::AddComment { content_id, .. }
            | Self::UpdateBody { content_id, .. } => content_id,
        }
    }

    pub fn apply(&self, content: &mut ItemContent) {
        let ItemContent::Issue {
            id,
            assignees,
            labels: current_labels,
            ..
        } = content
        else {
            return;
        };

        if id != self.content_id() {
            return;
        }

        match self {
            Self::EditLabels { add, remove, .. } => labels::apply(current_labels, add, remove),
            Self::ChangeDependency { .. }
            | Self::SetOrganizationPriority { .. }
            | Self::SetState { .. }
            | Self::AddComment { .. }
            | Self::UpdateBody { .. }
            | Self::Publish { .. }
            | Self::ChangeSubIssue { .. }
            | Self::DeleteIssue { .. } => {}
            Self::SetAssignees { add, remove, .. } => {
                for user in add {
                    if !assignees.iter().any(|assigned| assigned.id == user.id) {
                        assignees.push(user.clone());
                    }
                }

                assignees.retain(|user| !remove.iter().any(|removed| removed.id == user.id));
            }
        }
    }

    pub fn to_operations(&self) -> Vec<Operation> {
        if let Self::ChangeDependency { content_id, change } = self {
            return vec![Operation::ChangeIssueDependency {
                content: content_id.clone(),
                change: change.clone(),
            }];
        }

        if let Self::SetOrganizationPriority {
            content_id,
            field_id,
            to,
        } = self
        {
            return vec![Operation::SetOrganizationPriority {
                content: content_id.clone(),
                field: field_id.clone(),
                to: to.clone(),
            }];
        }
        if let Self::EditLabels {
            content_id,
            add,
            remove,
        } = self
        {
            let mut operations = Vec::new();
            if !add.is_empty() {
                operations.push(Operation::ChangeIssueLabels {
                    content: content_id.clone(),
                    add: true,
                    labels: add.iter().filter_map(|label| label.id.clone()).collect(),
                });
            }
            if !remove.is_empty() {
                operations.push(Operation::ChangeIssueLabels {
                    content: content_id.clone(),
                    add: false,
                    labels: remove.clone(),
                });
            }
            return operations;
        }
        if let Self::SetState { content_id, target } = self {
            return vec![Operation::SetIssueState {
                content: content_id.clone(),
                target: *target,
            }];
        }
        if let Self::DeleteIssue {
            content_id,
            confirmation,
            probe,
        } = self
        {
            return vec![Operation::DeleteIssue {
                content: content_id.clone(),
                confirmation: confirmation.clone(),
                probe: probe.clone(),
            }];
        }
        if let Self::ChangeSubIssue { content_id, change } = self {
            return vec![Operation::ChangeSubIssue {
                parent: content_id.clone(),
                change: change.clone(),
            }];
        }

        if let Self::Publish { action, .. } = self {
            return vec![Operation::PublishIssue {
                action: action.clone(),
            }];
        }

        if let Self::UpdateBody { content_id, body } = self {
            return vec![Operation::UpdateIssueBody {
                content_id: content_id.clone(),
                body: body.clone(),
            }];
        }

        if let Self::AddComment {
            content_id,
            request_id,
            body,
        } = self
        {
            return vec![Operation::AddComment {
                content_id: content_id.clone(),
                request_id: request_id.clone(),
                body: body.clone(),
            }];
        }

        let Self::SetAssignees {
            content_id,
            add,
            remove,
        } = self
        else {
            unreachable!("comment handled above")
        };
        let mut operations = Vec::new();

        if !add.is_empty() {
            operations.push(Operation::AddAssignees {
                assignable_id: content_id.clone(),
                assignee_ids: add.iter().map(|user| user.id.clone()).collect(),
            });
        }

        if !remove.is_empty() {
            operations.push(Operation::RemoveAssignees {
                assignable_id: content_id.clone(),
                assignee_ids: remove.iter().map(|user| user.id.clone()).collect(),
            });
        }

        operations
    }
}

#[cfg(test)]
#[path = "issue.test.rs"]
mod tests;

#[cfg(test)]
#[path = "issue.comments.test.rs"]
mod comment_tests;

#[cfg(test)]
#[path = "issue.body.test.rs"]
mod body_tests;
