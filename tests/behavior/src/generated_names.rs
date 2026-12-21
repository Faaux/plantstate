use plantstate::StateMachine;

plantstate::include_machine!(GeneratedNames);

struct GeneratedNames;
impl plantstate::Hooks for GeneratedNames {}

struct FirstOnGo;
struct Go;
struct Next;

#[test]
fn overlapping_private_dispatch_names() {
    let mut sm = StateMachine::new(GeneratedNames);
    sm.process_event(FirstOnGo);
    sm.process_event(Go);
    // `Is` on `Go` and the flag `OnGo` both prefer `is_on_go`.
    assert!(!sm.is_flag_set::<generated_names::OnGo>());
    sm.process_event(Go);
    assert!(sm.is_flag_set::<generated_names::OnGo>());
    assert!(sm.is_flag_set::<generated_names::Final>());
}

#[test]
fn simple_states_can_share_a_snake_case_spelling() {
    let mut sm = StateMachine::new(GeneratedNames);
    for (http, acronym) in [(true, false), (false, true), (false, false)] {
        sm.process_event(Next);
        assert_eq!(sm.is_flag_set::<generated_names::First>(), http);
        assert_eq!(sm.is_flag_set::<generated_names::Second>(), acronym);
    }
}
