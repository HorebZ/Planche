use super::*;
use crate::issue::priority::{PriorityField, PrioritySource};

impl Cache {
    pub fn project_priority(
        &self,
        project: &ProjectId,
        item: &ItemId,
    ) -> Result<Option<PrioritySource>> {
        let Some(meta) = self.meta(project)? else {
            return Ok(None);
        };
        let Some(raw) = self
            .items(project)?
            .into_iter()
            .find(|entry| &entry.id == item)
        else {
            return Ok(None);
        };
        if raw.archived || !matches!(raw.content, ItemContent::Issue { .. }) {
            return Ok(None);
        }

        let mut fields: Vec<_> = meta
            .fields
            .into_iter()
            .filter_map(|field| {
                if field.is_issue_field != Some(false) {
                    return None;
                }
                let selected = raw.option_for(&field.id).cloned();
                Some(PriorityField {
                    id: field.id,
                    name: field.name,
                    options: field.options?,
                    selected,
                })
            })
            .collect();

        for intent in self.intents(project)? {
            match intent {
                Intent::SetProjectPriority {
                    item_id,
                    field_id,
                    to,
                    ..
                }
                | Intent::MoveCard {
                    item_id,
                    field_id,
                    to,
                    ..
                } if &item_id == item => {
                    if let Some(field) = fields.iter_mut().find(|field| field.id == field_id) {
                        field.selected = to;
                    }
                }
                _ => {}
            }
        }

        let pending = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pending_mutation WHERE project_id = ?1 AND item_id = ?2
             AND project_account_id IS ?3 AND status IN ('pending', 'in_flight')
             AND json_extract(intent, '$.type') = 'set_project_priority')",
            params![
                project.as_str(),
                item.as_str(),
                self.mutation_account()?.as_ref().map(UserId::as_str)
            ],
            |row| row.get(0),
        )?;
        Ok(Some(PrioritySource {
            owner: meta.title,
            can_update: meta.can_update,
            pending,
            fields,
        }))
    }

    pub fn overlay_organization_priority(
        &self,
        account: &UserId,
        content: &ContentId,
        mut source: PrioritySource,
    ) -> Result<PrioritySource> {
        if !source.can_update {
            return Ok(source);
        }
        let mut statement = self.conn.prepare_cached(
            "SELECT intent FROM pending_mutation WHERE account_id = ?1 AND content_id = ?2 AND project_id IS NULL
             AND status IN ('pending', 'in_flight') AND json_extract(intent, '$.type') = 'set_organization_priority' ORDER BY seq",
        )?;
        for json in statement.query_map(params![account.as_str(), content.as_str()], |row| {
            row.get::<_, String>(0)
        })? {
            let intent = serde_json::from_str::<IssueIntent>(&json?)
                .map_err(|error| Error::Cache(error.to_string()))?;
            if let IssueIntent::SetOrganizationPriority { field_id, to, .. } = intent
                && source.validate(&field_id, to.as_ref()).is_ok()
                && let Some(field) = source.fields.iter_mut().find(|field| field.id == field_id)
            {
                field.selected = to;
                source.pending = true;
            }
        }
        Ok(source)
    }
}

#[cfg(test)]
#[path = "priority.test.rs"]
mod tests;
