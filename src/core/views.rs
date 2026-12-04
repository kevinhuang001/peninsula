//! Retain extension snapshots until the host observes an invalidation or the
//! declared refresh deadline. A missing widget is cached too.
use std::{
    collections::HashMap,
    hash::Hash,
    time::{Duration, Instant},
};

pub struct ViewCache<K, V>(HashMap<K, Entry<V>>);

struct Entry<V> {
    value: V,
    refresh_at: Option<Instant>,
}

impl<K, V> Default for ViewCache<K, V> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<K: Eq + Hash, V> ViewCache<K, V> {
    pub fn refresh_at(&self, id: &K) -> Option<Instant> {
        self.0.get(id).and_then(|entry| entry.refresh_at)
    }

    pub fn get(&self, id: &K) -> Option<&V> {
        self.0.get(id).map(|entry| &entry.value)
    }

    pub fn invalidate(&mut self, id: &K) {
        self.0.remove(id);
    }

    pub fn get_or_build(
        &mut self,
        id: K,
        now: Instant,
        build: impl FnOnce() -> (V, Option<Duration>),
    ) -> &V {
        use std::collections::hash_map::Entry as Slot;
        let create = || {
            let (value, interval) = build();
            Entry {
                value,
                refresh_at: interval.and_then(|period| now.checked_add(period)),
            }
        };
        let entry = match self.0.entry(id) {
            Slot::Vacant(slot) => slot.insert(create()),
            Slot::Occupied(mut slot) => {
                if slot
                    .get()
                    .refresh_at
                    .is_some_and(|deadline| now >= deadline)
                {
                    slot.insert(create());
                }
                slot.into_mut()
            }
        };
        &entry.value
    }
}

#[cfg(test)]
mod tests;
