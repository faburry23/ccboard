//! A map of tool-use ids that forgets its oldest entries beyond a limit, so a session
//! that runs for days cannot grow it without end.

use std::collections::{BTreeMap, HashMap};

/// The default number of ids remembered (pending calls, answered calls).
pub const MAX_IDS: usize = 10_000;

/// An insertion-ordered map keyed by id, bounded to `max` entries.
#[derive(Debug)]
pub struct BoundedMap<V> {
    max: usize,
    next: u64,
    entries: HashMap<String, (u64, V)>,
    order: BTreeMap<u64, String>,
}

impl<V> Default for BoundedMap<V> {
    fn default() -> Self {
        Self::new(MAX_IDS)
    }
}

impl<V> BoundedMap<V> {
    /// An empty map that keeps at most `max` entries.
    pub fn new(max: usize) -> Self {
        Self {
            max,
            next: 0,
            entries: HashMap::new(),
            order: BTreeMap::new(),
        }
    }

    /// Insert or replace; a replaced entry keeps its place. Drops the oldest beyond `max`.
    pub fn insert(&mut self, id: &str, value: V) {
        if let Some(entry) = self.entries.get_mut(id) {
            entry.1 = value;
            return;
        }
        self.next += 1;
        self.entries.insert(id.to_string(), (self.next, value));
        self.order.insert(self.next, id.to_string());
        while self.entries.len() > self.max {
            let Some((_, oldest)) = self.order.pop_first() else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }

    /// Remove and return an entry.
    pub fn remove(&mut self, id: &str) -> Option<V> {
        let (n, value) = self.entries.remove(id)?;
        self.order.remove(&n);
        Some(value)
    }

    /// The values, oldest first.
    pub fn values(&self) -> Vec<&V> {
        let ids = self.order.values();
        ids.filter_map(|id| self.entries.get(id).map(|(_, v)| v))
            .collect()
    }

    /// True when the id is in the map.
    pub fn contains(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    /// The ids, oldest first.
    pub fn ids(&self) -> Vec<&str> {
        self.order.values().map(String::as_str).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_and_their_order() {
        let mut map = BoundedMap::new(3);
        for i in 0..5 {
            map.insert(&format!("t{i}"), i);
        }
        assert_eq!(map.ids(), ["t2", "t3", "t4"]);
        assert_eq!(map.remove("t3"), Some(3));
        map.insert("t2", 20);
        assert_eq!(map.ids(), ["t2", "t4"]);
    }
}
