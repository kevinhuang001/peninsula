use super::*;
#[test]
fn settings_stay_open_without_pinning_and_closing_restores_hover_collapse() {
    let mut state = IslandState::default();
    state.observe_interaction(true, true, 0.2);
    assert!(state.expanded && !state.is_pinned());
    for _ in 0..100 {
        state.observe_interaction(false, true, 0.05);
    }
    assert!(state.expanded && !state.is_pinned());
    for _ in 0..8 {
        state.observe_interaction(false, false, 0.05);
    }
    assert!(!state.expanded);
}
