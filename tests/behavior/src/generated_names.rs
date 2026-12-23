plantstate::include_machine!(GeneratedNames);

struct GeneratedNames;
impl plantstate::Hooks<generated_names::Root> for GeneratedNames {}

struct FirstOnGo;
struct Go;
struct Next;

#[test]
fn generated_bindings_do_not_shadow_diagram_names() {
    use generated_names::flags::{Event, Frame, Root};
    let mut sm = generated_names::Machine::new(GeneratedNames);
    assert!(sm.is_flag_set::<Root>());
    assert!(sm.is_flag_set::<Event>());
    sm.process_event(Go);
    assert!(!sm.is_flag_set::<Event>());
    assert!(sm.is_flag_set::<Frame>());
}

#[test]
fn overlapping_private_dispatch_names() {
    let mut sm = generated_names::Machine::new(GeneratedNames);
    sm.process_event(FirstOnGo);
    sm.process_event(Go);
    // Reaching `Is` via `Go` must not set `OnGo` until the next `Go`.
    assert!(!sm.is_flag_set::<generated_names::flags::OnGo>());
    sm.process_event(Go);
    assert!(sm.is_flag_set::<generated_names::flags::OnGo>());
    assert!(sm.is_flag_set::<generated_names::flags::Final>());
}

#[test]
fn simple_states_can_share_a_snake_case_spelling() {
    let mut sm = generated_names::Machine::new(GeneratedNames);
    for (http, acronym) in [(true, false), (false, true), (false, false)] {
        sm.process_event(Next);
        assert_eq!(sm.is_flag_set::<generated_names::flags::First>(), http);
        assert_eq!(sm.is_flag_set::<generated_names::flags::Second>(), acronym);
    }
}
