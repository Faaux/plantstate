//! Constructor.cpp

use std::cell::Cell;
use std::rc::Rc;

use crate::support::fail_on_unhandled;

plantstate::include_machine!(Constructor);

struct Constructor {
    /// Shared with the test, which is a reference in Boost.
    external: Rc<Cell<i32>>,
    some_int: i32,
}

fail_on_unhandled!(Constructor, constructor);

fn change_context(context: &mut Constructor, _: &constructor::Event) {
    context.external.set(20);
}

#[test]
fn constructor_test() {
    let external = Rc::new(Cell::new(3));
    // `plantstate` has no machine which is not started yet, so this checks the context on its own.
    let context = Constructor {
        external: Rc::clone(&external),
        some_int: 5,
    };
    assert_eq!(context.external.get(), 3);
    assert_eq!(context.some_int, 5);

    external.set(10);
    assert_eq!(context.external.get(), 10);

    let p = constructor::Machine::new(context);
    assert_eq!(p.external.get(), 20);
}
