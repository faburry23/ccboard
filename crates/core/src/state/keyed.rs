//! An ordered list of entries addressed by key, holding at most `cap` entries: the
//! oldest go first. Serialized as the plain list.

use std::collections::{HashMap, VecDeque};

use serde::{Serialize, Serializer};

/// Entries in arrival order, found by key.
#[derive(Debug, Clone)]
pub struct Keyed<T> {
    cap: usize,
    base: usize,
    dropped: u64,
    entries: VecDeque<(String, T)>,
    index: HashMap<String, usize>,
}

impl<T> Keyed<T> {
    /// An empty list that keeps at most `cap` entries.
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            base: 0,
            dropped: 0,
            entries: VecDeque::new(),
            index: HashMap::new(),
        }
    }

    /// Add an entry at the end; returns the keys dropped to stay under the cap.
    pub fn push(&mut self, key: &str, value: T) -> Vec<String> {
        if let Some(slot) = self.get_mut(key) {
            *slot = value;
            return Vec::new();
        }
        self.index
            .insert(key.to_string(), self.base + self.entries.len());
        self.entries.push_back((key.to_string(), value));
        let mut dropped = Vec::new();
        while self.entries.len() > self.cap {
            if let Some((old, _)) = self.entries.pop_front() {
                self.index.remove(&old);
                dropped.push(old);
                self.dropped += 1;
            }
            self.base += 1;
        }
        dropped
    }

    /// Entries dropped to stay under the cap, ever.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The entry for a key.
    pub fn get(&self, key: &str) -> Option<&T> {
        let i = *self.index.get(key)? - self.base;
        self.entries.get(i).map(|(_, v)| v)
    }

    /// The entry for a key, to change it.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut T> {
        let i = *self.index.get(key)? - self.base;
        self.entries.get_mut(i).map(|(_, v)| v)
    }

    /// Every entry, oldest first.
    pub fn values(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.entries.iter().map(|(_, v)| v)
    }

    /// Every entry, to change them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = (&str, &mut T)> {
        self.entries.iter_mut().map(|(k, v)| (k.as_str(), v))
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<T: Serialize> Serialize for Keyed<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.values())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_in_order() {
        let mut k = Keyed::new(2);
        assert!(k.push("a", 1).is_empty());
        k.push("b", 2);
        assert_eq!(k.push("c", 3), ["a"]);
        assert_eq!(k.values().copied().collect::<Vec<_>>(), [2, 3]);
        *k.get_mut("b").unwrap() = 20;
        k.push("c", 30);
        assert_eq!(
            serde_json::to_value(&k).unwrap(),
            serde_json::json!([20, 30])
        );
        assert!(k.get("a").is_none());
        assert_eq!(k.dropped(), 1);
    }
}
