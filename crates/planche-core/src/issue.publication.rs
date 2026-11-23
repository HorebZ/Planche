use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::{ContentId, ItemId, ProjectId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Publication {
    Create {
        repository: String,
        title: String,
        body: String,
        #[serde(default)]
        parent_id: Option<ContentId>,
    },
    Convert {
        repository: String,
        project_id: ProjectId,
        item_id: ItemId,
    },
    AddToProject {
        project_id: ProjectId,
        issue: PublishedIssue,
    },
}

impl Publication {
    pub(crate) fn project(&self) -> Option<&ProjectId> {
        match self {
            Self::Convert { project_id, .. } | Self::AddToProject { project_id, .. } => {
                Some(project_id)
            }
            Self::Create { .. } => None,
        }
    }

    pub(crate) fn interrupted(&self) -> PublicationOutcome {
        match self {
            Self::AddToProject { issue, .. } => PublicationOutcome::AddFailed {
                issue: issue.clone(),
                message: "The project addition was interrupted. You can retry it safely.".into(),
            },
            _ => PublicationOutcome::Uncertain {
                message:
                    "GitHub did not confirm the publication. Check GitHub before trying again."
                        .into(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PublishedIssue {
    pub id: ContentId,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PublicationOutcome {
    Published {
        issue: PublishedIssue,
        added: bool,
    },
    Refused {
        message: String,
        github_url: Option<String>,
    },
    Uncertain {
        message: String,
    },
    AddFailed {
        issue: PublishedIssue,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PublicationReceipt {
    pub action: Publication,
    pub outcome: Option<PublicationOutcome>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PublicationChange {
    Submit { action: Publication },
    Add { project_id: ProjectId },
    Clear,
}
