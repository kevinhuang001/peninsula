use peninsula_contracts::{ExtensionId, Prompt};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

struct ActivePrompt {
    prompt: Prompt,
    remaining: Duration,
    deadline: Option<Instant>,
}

#[derive(Default)]
pub(super) struct PromptQueue {
    pending: VecDeque<Prompt>,
    active: Option<ActivePrompt>,
    visible: bool,
}

impl PromptQueue {
    pub(super) fn push(&mut self, prompt: Prompt) {
        self.pending.push_back(prompt);
    }

    pub(super) fn cancel_owner(&mut self, owner: &ExtensionId) {
        self.pending
            .retain(|prompt| &prompt.source_extension_id != owner);
        if self
            .active
            .as_ref()
            .is_some_and(|active| &active.prompt.source_extension_id == owner)
        {
            self.active = None;
        }
    }

    pub(super) fn next_wake(&self, now: Instant) -> Option<Instant> {
        match &self.active {
            Some(active) => active.deadline,
            None => (self.visible && !self.pending.is_empty()).then_some(now),
        }
    }

    pub(super) fn update(
        &mut self,
        now: Instant,
        visible: bool,
        valid: impl Fn(&Prompt) -> bool,
    ) -> Option<Prompt> {
        self.visible = visible;
        if let Some(active) = &mut self.active {
            match active.deadline {
                Some(deadline) if now >= deadline => self.active = None,
                Some(deadline) if !visible => {
                    active.remaining = deadline.saturating_duration_since(now);
                    active.deadline = None;
                }
                None if visible => active.deadline = Some(now + active.remaining),
                _ => {}
            }
        }
        if visible && self.active.is_none() {
            while let Some(prompt) = self.pending.pop_front() {
                if valid(&prompt) {
                    let duration = prompt.duration.max(Duration::from_millis(250));
                    self.active = Some(ActivePrompt {
                        prompt,
                        remaining: duration,
                        deadline: Some(now + duration),
                    });
                    break;
                }
            }
        }
        self.active.as_ref().map(|active| active.prompt.clone())
    }
}

#[cfg(test)]
mod tests {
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
}
