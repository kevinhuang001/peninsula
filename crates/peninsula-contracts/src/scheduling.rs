use crate::{Event, ExtensionId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledTask {
    pub task_id: String,
    pub deadline: std::time::Instant,
}

pub trait HostScheduler {
    fn invalidate(&mut self, extension_id: &ExtensionId);
    fn schedule_at(&mut self, task_id: &str, deadline: std::time::Instant);
    fn cancel(&mut self, task_id: &str);
    fn on_event(&mut self, event: Event);
}
