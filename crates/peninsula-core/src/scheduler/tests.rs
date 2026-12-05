use super::Dispatcher;
use peninsula_contracts::{Event, ExtensionId, HostScheduler};
use std::time::{Duration, Instant};

#[test]
fn invalidation_events_and_deadlines_are_dispatched_once() {
    let now = Instant::now();
    let mut dispatcher = Dispatcher::default();
    let extension = ExtensionId::builtin("test.timer");
    dispatcher.invalidate(&extension);
    dispatcher.on_event(Event::Custom("test.snapshot".into()));
    dispatcher.schedule_at("pomodoro", now + Duration::from_secs(1));
    dispatcher.schedule_at("cancelled", now);
    dispatcher.cancel("cancelled");
    assert_eq!(dispatcher.take_invalidated(), [extension].into());
    assert_eq!(dispatcher.due_tasks(now), Vec::<String>::new());
    assert_eq!(
        dispatcher.due_tasks(now + Duration::from_secs(1)),
        ["pomodoro"]
    );
    assert_eq!(
        dispatcher.drain_events().collect::<Vec<_>>(),
        [
            Event::Custom("test.snapshot".into()),
            Event::Custom("pomodoro".into())
        ]
    );
    assert!(dispatcher
        .due_tasks(now + Duration::from_secs(2))
        .is_empty());
}
