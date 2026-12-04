use peninsula_contracts::ActionInvocation;

/// Records every user action before forwarding it to the owning extension.
#[derive(Clone, Debug, Default)]
pub struct ActionDispatcher {
    history: Vec<ActionInvocation>,
}

impl ActionDispatcher {
    pub fn dispatch(
        &mut self,
        invocation: ActionInvocation,
        handler: impl FnOnce(&ActionInvocation) -> Result<(), String>,
    ) -> Result<(), String> {
        self.history.push(invocation.clone());
        handler(&invocation)
    }

    #[allow(dead_code)] // Retained for host diagnostics and focused dispatcher tests.
    pub fn history(&self) -> &[ActionInvocation] {
        &self.history
    }
}

#[cfg(test)]
mod tests;
