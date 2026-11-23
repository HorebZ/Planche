use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::{ContentId, SubIssues};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct RelatedIssue {
    pub id: ContentId,
    pub title: String,
    pub number: u32,
    pub repository: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SubIssuePage {
    pub parent: Option<RelatedIssue>,
    pub children: Vec<RelatedIssue>,
    pub summary: SubIssues,
    pub next_cursor: Option<String>,
    pub can_manage: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SubIssueCandidate {
    pub issue: RelatedIssue,
    pub parent: Option<RelatedIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SubIssueChange {
    Attach {
        child: ContentId,
        expected_parent: Option<ContentId>,
    },
    Detach {
        child: ContentId,
    },
    Move {
        child: ContentId,
        anchor: ContentId,
        before: bool,
    },
}

impl SubIssueChange {
    pub(crate) fn validate(&self, parent: &ContentId) -> crate::Result<()> {
        let child = match self {
            Self::Attach { child, .. } | Self::Detach { child } => child,
            Self::Move { child, anchor, .. } => {
                if anchor == child || anchor == parent || anchor.as_str().is_empty() {
                    return Err(crate::Error::SubIssue(
                        "Choose another sub-issue as the position.".into(),
                    ));
                }
                child
            }
        };
        if child == parent || child.as_str().is_empty() {
            return Err(crate::Error::SubIssue(
                "An issue cannot be its own sub-issue.".into(),
            ));
        }

        Ok(())
    }
}
