use super::ActionDispatcher;
use peninsula_contracts::{Action, ActionInvocation, ExtensionId};

#[test]
fn action_is_recorded_before_dispatch_even_when_it_fails() {
    let invocation = ActionInvocation {
        source_extension_id: ExtensionId::builtin("test.timer"),
        action: Action::Toggle,
    };
    let mut dispatcher = ActionDispatcher::default();
    assert!(dispatcher
        .dispatch(invocation.clone(), |_| Err("failed".into()))
        .is_err());
    assert_eq!(dispatcher.history(), &[invocation]);
}
