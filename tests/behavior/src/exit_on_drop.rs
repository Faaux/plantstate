use std::cell::RefCell;
use std::rc::Rc;

use plantstate::StateMachine;

plantstate::include_machine!(ExitOnDrop);

/// The exits are shared with the test, as the context is dropped with the state machine.
struct ExitOnDrop {
    exits: Rc<RefCell<Vec<&'static str>>>,
}

impl plantstate::Hooks for ExitOnDrop {}

fn leave(context: &mut ExitOnDrop, event: &ExitOnDropEvent, state: &'static str) {
    assert!(matches!(event, ExitOnDropEvent::NoEvent));
    context.exits.borrow_mut().push(state);
}

fn leave_inner(context: &mut ExitOnDrop, event: &ExitOnDropEvent, _: &mut ExitOnDropQueue) {
    leave(context, event, "Inner");
}

fn leave_other(context: &mut ExitOnDrop, event: &ExitOnDropEvent, _: &mut ExitOnDropQueue) {
    leave(context, event, "Other");
}

fn leave_outer(context: &mut ExitOnDrop, event: &ExitOnDropEvent, _: &mut ExitOnDropQueue) {
    leave(context, event, "Outer");
}

fn leave_side(context: &mut ExitOnDrop, event: &ExitOnDropEvent, _: &mut ExitOnDropQueue) {
    leave(context, event, "Side");
}

#[test]
fn drop_exits_inner_to_outer_and_bottom_to_top() {
    let exits = Rc::new(RefCell::new(Vec::new()));
    {
        let _sm = StateMachine::new(ExitOnDrop {
            exits: Rc::clone(&exits),
        });
        assert!(exits.borrow().is_empty());
    }

    assert_eq!(*exits.borrow(), ["Side", "Other", "Inner", "Outer"]);
}
