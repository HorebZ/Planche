use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::Label;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct CachedIssueLabels {
    pub catalog: Option<Vec<Label>>,
    pub pending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum IssueLabelCatalog {
    Ready { labels: Vec<Label> },
    ReadOnly,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IssueLabelChange {
    Updated,
    ReadOnly,
    Unavailable,
}

pub(crate) fn apply(labels: &mut Vec<Label>, add: &[Label], remove: &[String]) {
    labels.retain(|label| label.id.as_ref().is_none_or(|id| !remove.contains(id)));

    for label in add {
        let existing = labels.iter_mut().find(|existing| {
            existing
                .id
                .as_ref()
                .map_or(existing.name == label.name, |id| {
                    Some(id) == label.id.as_ref()
                })
        });
        if let Some(existing) = existing {
            if existing.id.is_none() {
                *existing = label.clone();
            }
        } else {
            labels.push(label.clone());
        }
    }
}
