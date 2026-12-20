//! TestConstructorMovableOnlyTypes.cpp

use plantstate::StateMachine;

use crate::support::*;

plantstate::include_machine!(BistableSwitch);

struct Toggle;

/// Cannot be cloned, only moved.
struct Lightbulb {
    current: i32,
}

struct BistableSwitch {
    bulb: Box<Lightbulb>,
}

impl BistableSwitch {
    fn new(mut bulb: Box<Lightbulb>, load: i32) -> Self {
        assert_eq!(bulb.current, 3);
        assert_eq!(load, 5);
        bulb.current = 10;
        Self { bulb }
    }
}

fail_on_unhandled!(BistableSwitch);

fn turn_on(switch: &mut BistableSwitch, _: &Toggle, _: &mut BistableSwitchQueue) {
    switch.bulb.current = 11;
}

fn turn_off(switch: &mut BistableSwitch, _: &Toggle, _: &mut BistableSwitchQueue) {
    switch.bulb.current = 9;
}

#[test]
fn test_constructor_movable_only_types() {
    let bulb = Box::new(Lightbulb { current: 3 });
    let mut bs = StateMachine::new(BistableSwitch::new(bulb, 5));
    assert_eq!(bs.bulb.current, 10);

    bs.process_event(Toggle);
    assert_eq!(bs.bulb.current, 11);

    bs.process_event(Toggle);
    assert_eq!(bs.bulb.current, 9);
}
