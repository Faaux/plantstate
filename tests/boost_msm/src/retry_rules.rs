//! Not from Boost: a rule for retrying deferred events which no test of Boost covers.

use plantstate::{Outcome, StateMachine};

use crate::support::*;

plantstate::include_machine!(RetryRules);

struct Ping;
struct Pong;
struct Go;

#[derive(Default)]
struct RetryRules {
    pings: u32,
}

fail_on_unhandled!(RetryRules);

fn count_ping(context: &mut RetryRules, _: &Ping, _: &mut RetryRulesQueue) {
    context.pings += 1;
}

fn accepts_pong(_: &RetryRules, _: &Pong) -> bool {
    false
}

#[test]
fn rejected_event_restarts_the_retries() {
    let mut sm = StateMachine::new(RetryRules::default());

    // Handled by one region and deferred by the other, so it is retried once right away.
    assert_eq!(sm.process_event(Ping), Outcome::Handled);
    assert_eq!(sm.pings, 2);
    assert_eq!(sm.process_event(Pong), Outcome::Deferred);

    // `Ping` is retried and deferred again. The guard rejects `Pong`, which is gone after that, and the
    // retries start over. So `Ping` is retried a second time.
    sm.process_event(Go);
    assert_eq!(sm.pings, 4);
}
