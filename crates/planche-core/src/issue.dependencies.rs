use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::{ContentId, IssueState};
use crate::issue::sub_issues::RelatedIssue;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DependencyDirection {
    BlockedBy,
    Blocking,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DependencyChange {
    pub direction: DependencyDirection,
    pub other: ContentId,
    pub add: bool,
}

impl DependencyChange {
    pub(crate) fn endpoints<'a>(
        &'a self,
        content: &'a ContentId,
    ) -> Result<(&'a ContentId, &'a ContentId)> {
        if &self.other == content || self.other.as_str().is_empty() {
            return Err(Error::IssueDependency(
                "An issue cannot block itself. Choose another issue.".into(),
            ));
        }
        Ok(match self.direction {
            DependencyDirection::BlockedBy => (content, &self.other),
            DependencyDirection::Blocking => (&self.other, content),
        })
    }
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct DependencyIssue {
    pub issue: RelatedIssue,
    pub state: IssueState,
    pub can_manage: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct DependencyPage {
    pub issues: Vec<DependencyIssue>,
    pub total: u32,
    pub inaccessible: bool,
    pub next_cursor: Option<String>,
    pub can_manage: bool,
}

pub struct DependencyCounts {
    pub content: ContentId,
    pub blocked_by: u32,
    pub blocking: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DependencyStatus {
    Closed,
    Unverified,
    Blocked { open_blockers: u32 },
    Assigned { assignees: u32 },
    Available,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct DependencyBoardIssue {
    pub id: ContentId,
    pub classification: DependencyStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct DependencyBoard {
    pub issues: Vec<DependencyBoardIssue>,
    pub warning: Option<String>,
}
