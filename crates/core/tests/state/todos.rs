use ccboard_core::model::TodoSource;
use ccboard_core::state::Slice;

use super::state_of;

#[test]
fn task_tools_list_with_the_turn_each_item_changed() {
    let (state, _, _) = state_of("tasks.jsonl");
    let t = &state.todos;
    assert_eq!(
        (t.items.len(), t.done, t.source),
        (3, 3, Some(TodoSource::Tasks))
    );
    assert!(t.items.iter().all(|i| i.changed_turn == 1));
}

#[test]
fn todowrite_list() {
    let (state, _, _) = state_of("todowrite.jsonl");
    assert_eq!((state.todos.items.len(), state.todos.done), (3, 3));
    assert_eq!(state.todos.source, Some(TodoSource::TodoWrite));
}

#[test]
fn snapshot() {
    let (state, _, _) = state_of("tasks.jsonl");
    insta::assert_json_snapshot!("todos", state.todos.snapshot());
}
