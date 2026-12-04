use super::*;
use peninsula_contracts::ViewNode;

fn prompt(owner: &'static str) -> Prompt {
    Prompt::new(
        ExtensionId::builtin(owner),
        ExtensionId::builtin("test/prompt"),
        ViewNode::text("", Default::default()),
        Duration::from_secs(1),
    )
}

#[test]
fn hidden_prompts_pause_and_resume_their_remaining_deadline() {
    let mut queue = PromptQueue::default();
    let now = Instant::now();
    queue.push(prompt("test.owner"));
    assert!(queue.update(now, true, |_| true).is_some());
    assert_eq!(queue.next_wake(now), Some(now + Duration::from_secs(1)));

    queue.update(now + Duration::from_millis(250), false, |_| true);
    assert_eq!(queue.next_wake(now), None);

    let resume = now + Duration::from_secs(3);
    assert!(queue.update(resume, true, |_| true).is_some());
    let expiry = resume + Duration::from_millis(750);
    assert_eq!(queue.next_wake(resume), Some(expiry));
    assert!(queue.update(expiry, true, |_| true).is_none());
}

#[test]
fn canceled_owners_and_unregistered_prompts_do_not_block_the_queue() {
    let mut queue = PromptQueue::default();
    let now = Instant::now();
    for id in ["test.stopped", "test.unregistered", "test.valid"] {
        queue.push(prompt(id));
    }
    queue.cancel_owner(&ExtensionId::builtin("test.stopped"));
    let active = queue
        .update(now, true, |entry| {
            entry.source_extension_id.as_str() == "test.valid"
        })
        .unwrap();
    assert_eq!(active.source_extension_id.as_str(), "test.valid");
}
