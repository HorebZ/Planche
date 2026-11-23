use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::ItemContent;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct IssueDeletionConfirmation {
    pub repository: String,
    pub number: u32,
    pub title: String,
}

impl IssueDeletionConfirmation {
    pub(crate) fn matches(&self, issue: &ItemContent) -> bool {
        matches!(issue, ItemContent::Issue { repo, number, title, .. }
            if self.repository == *repo && self.number == *number && self.title == *title)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct IssueDeletionProbe {
    pub repository_id: String,
    pub repository_permission: Option<String>,
}
