use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::{ContentId, FieldId, IssueState, OptionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IssueStateTarget {
    Open,
    Completed,
    NotPlanned,
}

impl IssueStateTarget {
    pub fn state(self) -> IssueState {
        match self {
            Self::Open => IssueState::Open,
            Self::Completed | Self::NotPlanned => IssueState::Closed,
        }
    }

    pub(crate) fn reason(self) -> Option<&'static str> {
        match self {
            Self::Open => None,
            Self::Completed => Some("COMPLETED"),
            Self::NotPlanned => Some("NOT_PLANNED"),
        }
    }

    pub(crate) fn matches(self, observed: &ObservedIssueState) -> bool {
        observed.state == self.state()
            && self
                .reason()
                .is_none_or(|reason| observed.reason.as_deref() == Some(reason))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct IssueStatusMapping {
    pub field_id: FieldId,
    pub option_id: OptionId,
    pub target: IssueStateTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservedIssueState {
    pub state: IssueState,
    pub reason: Option<String>,
    pub can_close: bool,
    pub can_reopen: bool,
    pub can_update: bool,
}

impl ObservedIssueState {
    pub(crate) fn same_state(&self, other: &Self) -> bool {
        self.state == other.state && self.reason == other.reason
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StateWork {
    pub content: ContentId,
    pub target: IssueStateTarget,
    pub expected: IssueState,
    pub baseline: Option<ObservedIssueState>,
    pub project_steps: usize,
    pub project_sent: bool,
    pub sent: bool,
}

impl StateWork {
    pub fn new(content: ContentId, target: IssueStateTarget, expected: IssueState) -> Self {
        Self {
            content,
            target,
            expected,
            baseline: None,
            project_steps: 0,
            project_sent: false,
            sent: false,
        }
    }
}
