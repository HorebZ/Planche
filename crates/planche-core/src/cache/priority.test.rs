use super::*;
use crate::github::{fixtures::PROJECT_META, ops::decode_project_meta};
use crate::intent::Operation;

fn field(id: &str, name: &str, mirrored: Option<bool>) -> Field {
    Field {
        id: FieldId(id.into()),
        name: name.into(),
        data_type: "SINGLE_SELECT".into(),
        is_issue_field: mirrored,
        options: Some(
            ["high", "low"]
                .map(|name| SelectOption {
                    id: OptionId(name.into()),
                    name: name.into(),
                    color: "BLUE".into(),
                })
                .to_vec(),
        ),
    }
}

#[test]
fn project_priority_targets_one_project_and_remains_valid_after_rename() {
    let mut cache = Cache::open(":memory:").unwrap();
    cache.activate_account(&UserId("account".into())).unwrap();
    let mut first = decode_project_meta(PROJECT_META).unwrap();
    first
        .fields
        .push(field("priority1", "Priority", Some(false)));
    first
        .fields
        .push(field("mirrored", "Mirrored priority", Some(true)));
    first
        .fields
        .push(field("legacy", "Unverified priority", None));
    let mut second = first.clone();
    second.id = ProjectId("another-project".into());
    second.number += 1;
    second.fields = vec![field("priority2", "Priority", Some(false))];
    second.views.clear();

    let record = crate::fixtures::issue_record();
    let first_item = Item {
        id: ItemId("first-card".into()),
        archived: false,
        single_selects: vec![(FieldId("priority1".into()), OptionId("low".into()))],
        content: record.content.clone(),
        updated_at: String::new(),
    };
    let second_item = Item {
        id: ItemId("second-card".into()),
        single_selects: vec![(FieldId("priority2".into()), OptionId("low".into()))],
        ..first_item.clone()
    };
    cache
        .write_snapshot(&first, std::slice::from_ref(&first_item), false)
        .unwrap();
    cache
        .write_snapshot(&second, std::slice::from_ref(&second_item), false)
        .unwrap();
    let set = Intent::SetProjectPriority {
        project_id: first.id.clone(),
        item_id: first_item.id.clone(),
        field_id: FieldId("priority1".into()),
        to: Some(OptionId("high".into())),
    };
    let forged = |id: &str| Intent::SetProjectPriority {
        project_id: first.id.clone(),
        item_id: first_item.id.clone(),
        field_id: FieldId(id.into()),
        to: Some(OptionId("high".into())),
    };

    for id in ["priority2", "mirrored", "legacy", "missing"] {
        assert!(cache.enqueue(&forged(id)).is_err());
    }
    let seq = cache.enqueue(&set).unwrap();
    first
        .fields
        .iter_mut()
        .find(|field| field.id.as_str() == "priority1")
        .unwrap()
        .name = "Release priority".into();
    cache
        .write_snapshot(&first, std::slice::from_ref(&first_item), false)
        .unwrap();
    let a = cache
        .project_priority(&first.id, &first_item.id)
        .unwrap()
        .unwrap();
    let b = cache
        .project_priority(&second.id, &second_item.id)
        .unwrap()
        .unwrap();

    assert_eq!(a.fields[0].name, "Release priority");
    assert_eq!(a.fields[0].selected.as_ref().unwrap().as_str(), "high");
    assert_eq!(b.fields[0].selected.as_ref().unwrap().as_str(), "low");
    assert!(a.pending && !b.pending);
    let board = cache.board(&first.id, None).unwrap().unwrap();
    assert!(
        matches!(intent::to_operations(&set, &board).unwrap().as_slice(),
        [Operation::SetSingleSelect { project_id, field_id, .. }]
            if project_id == &first.id && field_id.as_str() == "priority1")
    );
    cache.remove(seq).unwrap();
    let clear = Intent::SetProjectPriority {
        project_id: first.id.clone(),
        item_id: first_item.id.clone(),
        field_id: FieldId("priority1".into()),
        to: None,
    };
    cache.enqueue(&clear).unwrap();
    assert!(
        cache
            .project_priority(&first.id, &first_item.id)
            .unwrap()
            .unwrap()
            .fields[0]
            .selected
            .is_none()
    );
    assert!(matches!(
        intent::to_operations(&clear, &board).unwrap().as_slice(),
        [Operation::ClearFieldValue { .. }]
    ));

    first.can_update = false;
    cache.write_snapshot(&first, &[first_item], false).unwrap();
    assert!(matches!(cache.enqueue(&set), Err(Error::ReadOnlyProject)));
}
