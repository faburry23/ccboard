//! The to-do list from both mechanisms, with the turn each item last changed.

use std::collections::HashMap;

use serde::Serialize;

use super::{Delta, Slice, set};
use crate::model::{Event, EventBody, TodoItem, TodoSource};

/// One item with the turn its status last changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TodoEntry {
    /// The item.
    #[serde(flatten)]
    pub item: TodoItem,
    /// The turn its status last changed.
    pub changed_turn: u32,
}

/// The todos slice.
#[derive(Debug, Default, Serialize)]
pub struct Todos {
    /// The items, in order.
    pub items: Vec<TodoEntry>,
    /// Which mechanism the list came from.
    pub source: Option<TodoSource>,
    /// Carried over from the previous session, not yet recreated by Claude.
    pub carried: bool,
    /// Items done.
    pub done: usize,
    /// The turn of the latest update.
    pub turn: u32,
    #[serde(skip)]
    changed: HashMap<String, (String, u32)>,
}

fn key(item: &TodoItem) -> String {
    item.id.clone().unwrap_or_else(|| item.subject.clone())
}

impl Slice for Todos {
    const NAME: &'static str = "todos";

    fn apply(&mut self, event: &Event) -> Vec<Delta> {
        let EventBody::TodoUpdate(u) = &event.body else {
            return Vec::new();
        };
        if !u.carried && self.carried {
            self.changed.clear(); // Claude recreated the list: start over
        }
        let mut items = Vec::new();
        for item in &u.items {
            let k = key(item);
            let changed_turn = match self.changed.get(&k) {
                Some((status, turn)) if *status == item.status => *turn,
                _ => event.turn,
            };
            self.changed.insert(k, (item.status.clone(), changed_turn));
            items.push(TodoEntry {
                item: item.clone(),
                changed_turn,
            });
        }
        self.done = items
            .iter()
            .filter(|i| i.item.status == "completed")
            .count();
        self.items = items;
        self.source = Some(u.source);
        self.carried = u.carried;
        self.turn = event.turn;
        vec![set(Self::NAME, &*self)]
    }
}
