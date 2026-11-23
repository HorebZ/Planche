use serde::Serialize;
use specta::Type;

use crate::domain::{FieldId, OptionId, SelectOption};
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PriorityField {
    pub id: FieldId,
    pub name: String,
    pub options: Vec<SelectOption>,
    pub selected: Option<OptionId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PrioritySource {
    pub owner: String,
    pub can_update: bool,
    pub pending: bool,
    pub fields: Vec<PriorityField>,
}

impl PrioritySource {
    pub(crate) fn validate(
        &self,
        field: &FieldId,
        option: Option<&OptionId>,
    ) -> Result<&PriorityField> {
        if !self.can_update {
            return Err(Error::IssuePriority(
                "This priority source is read-only.".into(),
            ));
        }
        self.fields.iter().find(|candidate| &candidate.id == field && option.is_none_or(|id| {
            candidate.options.iter().any(|option| &option.id == id)
        })).ok_or_else(|| Error::IssuePriority("The field or option no longer exists. Refresh and choose a current field and value.".into()))
    }
}
