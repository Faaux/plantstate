//! Shared by all tests: the counters in the contexts and the functions every diagram needs.

/// Counts how often the given states are entered and exited.
///
/// Defines `StateCounters` with a field per state, and the functions `enter::state` and
/// `exit::state` for the diagram. They count in the fields `entered` and `exited` of the context.
macro_rules! count_states {
    ($Context:ident: $($state:ident),+ $(,)?) => {
        #[derive(Default)]
        struct StateCounters {
            $($state: u32),+
        }

        mod enter {
            $(pub fn $state(context: &mut super::$Context) {
                context.entered.$state += 1;
            })+
        }

        mod exit {
            $(pub fn $state(context: &mut super::$Context) {
                context.exited.$state += 1;
            })+
        }
    };
}

/// Defines actions which do nothing, like their counterparts in Boost.
macro_rules! empty_actions {
    ($($action:ident),+ $(,)?) => {
        $(fn $action<C>(_context: &mut C) {})+
    };
}

/// An unhandled event fails the test, like `no_transition` in Boost.
macro_rules! fail_on_unhandled {
    ($Context:ident, $module:ident) => {
        impl plantstate::Hooks<$module::Root> for $Context {
            fn on_unhandled(
                &mut self,
                _event: &$module::Event,
                _cb: &mut $module::CallbackContext<'_>,
            ) {
                panic!("unhandled event");
            }
        }
    };
}

pub(crate) use {count_states, empty_actions, fail_on_unhandled};
