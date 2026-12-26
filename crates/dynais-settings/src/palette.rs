use dynais_core::palette::{validate, SlashCommand};
use serde_json::{json, Value};

pub fn edit(list: &mut Vec<SlashCommand>, original: &str, value: Value) -> bool {
    let mut next = list.clone();
    let index = next.iter().position(|entry| entry.name == original);
    if value.as_object().is_some_and(|obj| obj.is_empty()) {
        let Some(index) = index else { return false };
        next.remove(index);
    } else {
        let Ok(entry) = serde_json::from_value::<SlashCommand>(value) else {
            return false;
        };
        if original.is_empty() {
            next.push(entry);
        } else if let Some(index) = index {
            next[index] = entry;
        } else {
            return false;
        }
    }
    if !validate(&next) {
        return false;
    }
    *list = next;
    true
}

// Shortcut indices are JSON numbers. They must never select a slash command.
pub fn confirmed(
    entries: Option<Vec<SlashCommand>>,
    selection: &[Value],
) -> Option<Vec<SlashCommand>> {
    let list = entries?;
    if list.is_empty() {
        return selection.contains(&json!("slash:clear")).then(Vec::new);
    }
    let chosen: Vec<_> = list
        .into_iter()
        .enumerate()
        .filter(|(i, _)| selection.contains(&json!(format!("slash:{i}"))))
        .map(|(_, mut item)| {
            item.confirm = true;
            item
        })
        .collect();
    (!chosen.is_empty()).then_some(chosen)
}

#[test]
fn editor_and_restore_use_distinct_approval() {
    let mut list = vec![];
    let mut item =
        json!({"name":"demo","command":"echo demo","description":"","icon":"","confirm":false});
    assert!(edit(&mut list, "", item.clone()));
    assert!(!edit(&mut list, "", item.clone()));
    assert!(!edit(&mut list, "unknown", json!({})));
    item["name"] = json!("settings");
    assert!(!edit(&mut list, "demo", item.clone()));
    item["name"] = json!("example");
    assert!(edit(&mut list, "demo", item));
    assert_eq!(list[0].name, "example");
    assert!(confirmed(
        Some(list.clone()),
        &[json!(0), json!("slash:1"), json!("slash:clear")]
    )
    .is_none());
    assert!(confirmed(Some(list.clone()), &[json!("slash:0")]).unwrap()[0].confirm);
    assert!(edit(&mut list, "example", json!({})));
    assert!(list.is_empty());
    assert!(confirmed(Some(vec![]), &[]).is_none());
    assert_eq!(
        confirmed(Some(vec![]), &[json!("slash:clear")]),
        Some(vec![])
    );
}
