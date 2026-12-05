use peninsula_contracts::{Event, ExtensionId, HostScheduler};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::Instant,
};

#[derive(Clone, Debug, Default)]
pub struct Dispatcher {
    invalidated: HashSet<ExtensionId>,
    events: VecDeque<Event>,
    deadlines: HashMap<String, Instant>,
}

impl Dispatcher {
    pub fn next_deadline(&self) -> Option<Instant> {
        self.deadlines.values().copied().min()
    }

    pub fn take_invalidated(&mut self) -> HashSet<ExtensionId> {
        std::mem::take(&mut self.invalidated)
    }

    pub fn drain_events(&mut self) -> impl Iterator<Item = Event> + '_ {
        self.events.drain(..)
    }

    pub fn due_tasks(&mut self, now: Instant) -> Vec<String> {
        let mut due: Vec<_> = self
            .deadlines
            .iter()
            .filter(|(_, deadline)| **deadline <= now)
            .map(|(task_id, _)| task_id.clone())
            .collect();
        due.sort();
        for task_id in &due {
            self.deadlines.remove(task_id);
            self.events.push_back(Event::Custom(task_id.clone()));
        }
        due
    }
}

impl HostScheduler for Dispatcher {
    fn invalidate(&mut self, extension_id: &ExtensionId) {
        self.invalidated.insert(extension_id.clone());
    }

    fn schedule_at(&mut self, task_id: &str, deadline: Instant) {
        self.deadlines.insert(task_id.to_owned(), deadline);
    }

    fn cancel(&mut self, task_id: &str) {
        self.deadlines.remove(task_id);
    }

    fn on_event(&mut self, event: Event) {
        self.events.push_back(event);
    }
}

#[cfg(test)]
mod tests;
