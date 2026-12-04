use super::*;

#[test]
fn reminders_follow_the_last_action_and_skip_missed_intervals() {
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
    let interval = Duration::from_secs(1800);
    let mut reminder = Reminder::new(start);
    assert!(!reminder.notify_if_due(start + interval - Duration::from_secs(1), interval));
    assert!(reminder.notify_if_due(start + interval, interval));
    assert!(!reminder.notify_if_due(start + interval, interval));
    assert!(reminder.notify_if_due(start + interval * 5, interval));
    assert_eq!(reminder.next_due(interval), start + interval * 6);
    let sip = start + interval * 5 + Duration::from_secs(30);
    reminder = Reminder::new(sip);
    assert_eq!(reminder.next_due(interval), sip + interval);
    assert_eq!(
        reminder.next_due(Duration::from_secs(600)),
        sip + Duration::from_secs(600)
    );
}
