use std::cell::RefCell;
use std::rc::Rc;

plantstate::include_machine!(ExitOnDrop);

/// The exits are shared with the test, as the context is dropped with the state machine.
struct ExitOnDrop {
    exits: Rc<RefCell<Vec<&'static str>>>,
}

impl plantstate::Hooks<exit_on_drop::Root> for ExitOnDrop {}

fn leave(context: &mut ExitOnDrop, event: &exit_on_drop::Event, state: &'static str) {
    assert!(matches!(event, exit_on_drop::Event::NoEvent));
    context.exits.borrow_mut().push(state);
}

fn leave_inner(context: &mut ExitOnDrop, event: &exit_on_drop::Event) {
    leave(context, event, "Inner");
}

fn leave_other(context: &mut ExitOnDrop, event: &exit_on_drop::Event) {
    leave(context, event, "Other");
}

fn leave_outer(context: &mut ExitOnDrop, event: &exit_on_drop::Event) {
    leave(context, event, "Outer");
}

fn leave_side(context: &mut ExitOnDrop, event: &exit_on_drop::Event) {
    leave(context, event, "Side");
}

#[test]
fn drop_exits_inner_to_outer_and_bottom_to_top() {
    let exits = Rc::new(RefCell::new(Vec::new()));
    {
        let _sm = exit_on_drop::Machine::new(ExitOnDrop {
            exits: Rc::clone(&exits),
        });
        assert!(exits.borrow().is_empty());
    }

    assert_eq!(*exits.borrow(), ["Side", "Other", "Inner", "Outer"]);
}
