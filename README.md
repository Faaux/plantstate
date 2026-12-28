# plantstate

Draw a state machine in [PlantUML](https://plantuml.com/state-diagram), get Rust code for it at build time.

The diagram defines the states and transitions. You write the data, events, guards and actions in plain Rust. The behavior follows [Boost.MSM](https://www.boost.org/doc/libs/release/libs/msm/): nested states, orthogonal regions, deferred events, anonymous transitions and flags.

- **Easy to use.** No state structs to write, few generics, and mistakes are compile errors.
- **Pleasant to debug.** The generated code is a normal Rust file. "Go to definition" opens it, breakpoints work in it.
- **Fast dispatch.** Finding the transitions for an event takes constant time per active region.

## Example

The diagram, in `src/machines/player.puml`:

```text
@startuml Player
    [*]     -> Stopped
    Stopped -> Playing : Play / start_motor [has_disc]
    Playing -> Stopped : Stop
    Playing : flag Spinning
@enduml
```

`Cargo.toml`:

```toml
[dependencies]
plantstate = "0.1"

[build-dependencies]
plantstate-build = "0.1"
```

`build.rs`:

```rust
fn main() {
    plantstate_build::generate(["src/machines"]);
}
```

The code you write:

```rust
use plantstate::{Hooks, Outcome, StateMachine};

plantstate::include_machine!(Player);

// Context: your data
struct Player {
    disc: Option<String>,
}
impl Hooks for Player {
    // Simple hooks that are called when e.g. an internally sent event has no matching transition
}

// Events
struct Play;
struct Stop;

// Guard
fn has_disc(player: &Player) -> bool {
    player.disc.is_some()
}

// Action
fn start_motor(_player: &mut Player) {}

fn main() {
    let mut player = StateMachine::new(Player { disc: None });
    assert_eq!(player.process_event(Play), Outcome::GuardRejected);

    player.disc = Some("Abbey Road".into());
    assert_eq!(player.process_event(Play), Outcome::Handled);
    assert!(player.is_flag_set::<player::Spinning>());
}
```

[`examples/debug_demo`](https://github.com/Faaux/plantstate/tree/main/examples/debug_demo) is a larger example with nested states, regions, deferral and posted events.

## What you write

| Piece | Form | Notes |
|---|---|---|
| Context | `struct Player` | Your data. Owned by the state machine. |
| Event | Any Rust type | Passed by value, does not need `Clone`. |
| Transition guard | `fn(&Player) -> bool` | Read-only context. Event and machine are optional. |
| Transition action | `fn(&mut Player)` | Mutable context. Event and machine are optional. |
| Entry, exit | `fn(&mut Player, &PlayerEvent, &mut PlayerQueue)` | Gets the event enum, because different events can lead here. |
| Hooks | `impl Hooks for Player {}` | Required, but every function in it is optional. |

- **Lookup:** guards and actions are free functions. The diagram names them, and events, by Rust path (`actions::skip`). Paths are resolved from the module that calls `include_machine!`, even inside composite states. Use `crate::` for the crate root and `::other_crate::` for an external crate.
- **Sharing a transition callback:** omit the event or take it by reference generically, e.g. `fn log<E>(_: &mut Player, _: &E)`.
- **`*` and anonymous transitions:** their guards and actions can take `&PlayerEvent`, as there is no single event type.
- **No event:** for the initial entry, anonymous transitions and the exit on drop, the event is `PlayerEvent::NoEvent`.

### Transition callbacks

Always put the context first, then optionally the event by reference and the machine by value, in that order. For a `Play` transition, the four forms are:

| Guard | Action |
|---|---|
| `fn(&Player) -> bool` | `fn(&mut Player)` |
| `fn(&Player, &Play) -> bool` | `fn(&mut Player, &Play)` |
| `fn(&Player, Machine<'_, Player>) -> bool` | `fn(&mut Player, Machine<'_, Player>)` |
| `fn(&Player, &Play, Machine<'_, Player>) -> bool` | `fn(&mut Player, &Play, Machine<'_, Player>)` |

`Machine` can read flags in any region and post events, but cannot re-enter the state machine. For example, given `Playing : flag Spinning`, an anonymous guard in another region can read it without taking an event:

```rust
use plantstate::Machine;

fn spinning(_: &Player, machine: Machine<'_, Player>) -> bool {
    machine.is_flag_set::<player::Spinning>()
}

fn stop_if_spinning(_: &mut Player, mut machine: Machine<'_, Player>) {
    if machine.is_flag_set::<player::Spinning>() {
        machine.post(Stop);
    }
}
```

Posts are processed after the current event, before `process_event` returns. A guard's posts are queued even if the guard rejects. Existing actions taking `(&mut Player, &Play, &mut PlayerQueue)` still work. To read flags as well, replace the queue argument with `mut machine: Machine<'_, Player>` and use `machine.post(...)`.

Entry and exit actions still take `(&mut Player, &PlayerEvent, &mut PlayerQueue)` and post with `queue.post(Stop)`. Their guards take `(&Player, &PlayerEvent)`. Either can take an additional last argument `flags: plantstate::Flags<'_, Player>` to read `flags.is_flag_set::<player::Spinning>()`.

### When flags are visible

A flag is set while **any** state carrying it is active. A composite keeps its flags while its children change. The view reflects the point at which the callback runs:

- Transition guards see the source state. Internal transitions keep it active throughout.
- A state's flags become visible before its entry guards and actions, before its children enter. They remain visible through its exit guards and actions, after its children have exited. This also applies to initial entry and exit on drop.
- External transition actions run after the source exits and before the target enters, even on a self-transition. Parents and other active regions still contribute their flags.
- Later regions see changes made by earlier regions during the same dispatch. Anonymous guards run after initial entry and after all regions have seen a handled event. Each anonymous transition's changes are visible to subsequent guards.

## Diagram syntax

| Syntax | Meaning |
|---|---|
| `@startuml Player` | Start of the diagram. The name is the name of the context type. |
| `[*] -> A` | Initial state. Every region needs exactly one. |
| `A -> B : Event / action1, action2 [guard]` | Transition. Every part of the label is optional. |
| `A -> A : Event` | Self-transition: leaves and re-enters `A` |
| `A -> A : -Event / action` | Internal transition: no exit, no entry |
| `A -> A : -Event / defer` | Defers the event. `defer` is built in and cannot be combined with other actions or a state change. A guard is fine. |
| `A -> B : *` | Transition on any event in the diagram. Ranks by its position, like any other transition. |
| `A -> B`, `A -> B : / action [guard]` | Anonymous transition, taken without an event |
| `A : entry action`, `A : exit action` | Entry and exit actions |
| `A : flag Name` | Flag |
| `state A { ... }` | Composite state |
| `--` or `\|\|` on its own line | Separates orthogonal regions |

Guards can be combined with `!`, `&&`, `||` and parentheses.

If the whole diagram is wrapped in a single `state Player { ... }`, that state is folded away and its regions become the root regions.

## Behavior

The general rule is **top to bottom, as written in the diagram**.

**Processing an event:**

1. Every root region gets the event, top to bottom. Later regions see the context and flag changes of earlier ones.
2. Within a region, the active state's children get the event first. The state itself only gets it if no child handled or deferred it.
3. The transitions of that state for that event are tried top to bottom. The first one whose guard passes is taken.

**Taking a transition:**

1. Exit the old state, inner to outer, regions bottom to top.
2. Run the actions, left to right.
3. Enter the new state, outer to inner, regions top to bottom.

Exit is the exact reverse of entry, like dropping values in Rust.

**After each event** (including deferred ones), in this order:

1. If it was handled, anonymous transitions are taken until none applies.
2. If it was handled, deferred events are retried.
3. Posted events are processed, oldest first. Each of them goes through steps 1 and 2 as well.

**Deferred events** are retried:

- After a handled event, every deferred event is retried, oldest first.
- As soon as a retried event is handled, or rejected by a guard, instead of being deferred again, all others are retried once more from the oldest one, as the new state may handle more of them.
- Events which are deferred again each time wait for the next handled event.
- If one region handles an event while another defers it, the event is also retried. All regions see it again, including the one that already handled it.

An event that two regions defer is stored once, and there is a single queue for the whole state machine.

**Dropping the state machine** exits the active states, in the same order as a transition does. Events posted by these exit actions are dropped.

## Generated code

`plantstate_build::generate` takes one or more folders and generates the code for every `.puml` file in them. It fails the build if a diagram cannot be parsed or is not valid, for example if a region has no initial state or a state cannot be reached from it. Guards are not taken into account.

`include_machine!(Player)` includes the code and makes these names available next to the context (name taken from after `@startuml Name` here: `Player`):

| Name | Purpose |
|---|---|
| `PlayerEvent` | Enum of all events in the diagram, plus `NoEvent` |
| `PlayerQueue` | The queue passed to entry, exit and legacy transition actions |
| `PlayerMachine` | Trait with `process_event`. Import it to call `process_event` from other modules. |
| `player` | Module with the generated code and the flags |

A composite state `Playing` gets its own module, `player::playing`, so two composite states can both contain an `Idle`. Dispatch is one `match` per region on state and event. The transitions for a state and an event are a function such as `stopped_on_play`, with their diagram lines as its doc comment.

### Names

Diagram names and generated identifiers must be valid Rust identifiers, not keywords or raw identifiers. The generator reports conflicting public names instead of renaming them. It only adds numeric suffixes to private helpers.

- States, events and flags can share a name. For instance, `Ready : flag Ready` sets `player::Ready` without hiding an event type `Ready` in your module.
- Diagrams and composite states generate snake-case modules. `Match` would generate the keyword `match`, and a lowercase context `player` would conflict with its own module. Use a name like `MatchPlayer` instead.
- Simple states `HttpReady` and `HTTPReady` can coexist. As sibling composites they would both generate `http_ready`, and as flags they would both generate the public accessor `is_http_ready`. Both cases are errors.
- The event enum uses the last component of each event path. `audio::Play` and `video::Play` would both need a `Play` variant, and `NoEvent` is reserved. Use distinct Rust import aliases in the diagram in these cases.
- Leave the four names in the table above free in the module that calls `include_machine!`. Flags live inside `player`, alongside `PlayerEvent`, `PlayerQueue`, `PlayerMachine`, `PlayerStates` and the composite modules, so they cannot reuse those names.

## Limits

- One state machine per context type.
- Composite states cannot be reused in other diagrams.
- Callbacks that keep posting to each other loop forever. The same goes for a cycle of anonymous transitions.
- If an action panics, the old state stays active although its exit actions may already have run. Dropping the state machine runs them again.
- If an exit action panics while the state machine is dropped during another panic, the process aborts.

Not supported yet, the build fails with an error for each of these:

- Transitions across the border of a composite state or region. To leave a composite state, let an action post an event which the composite state handles.
- `A -> [*]`
- `[*] -> A : / action`. Use an entry action of `A` instead.
- History, choice, fork and join

## Logging

With the feature `tracing`, the state machine logs what it does with [tracing](https://crates.io/crates/tracing). Without it, the calls compile to nothing.

```toml
[dependencies]
plantstate = { version = "0.1", features = ["tracing"] }
```

Everything is logged with the target `plantstate`, whichever module the state machine is in. `RUST_LOG=plantstate=debug` turns it on.

| Level | What is logged |
|---|---|
| `DEBUG` | Every transition taken, as its line in the diagram. Every event which is deferred, rejected by a guard or unhandled. |
| `TRACE` | Entering and leaving each state |

Every event passed to `process_event` gets a span with the names of the state machine and the event. Posted and retried events get a span within it, `posted` or `retry`. The initial entry gets `start` and the exit on drop `stop`. So `RUST_LOG='plantstate[{machine=Player}]=trace'` shows a single state machine.

## Crates

| Crate | Role |
|---|---|
| `plantstate` | Small runtime: `StateMachine`, `Queue`, `Outcome`, `Hooks` |
| `plantstate-build` | Finds the diagrams and generates the code |
| `plantstate-puml` | Parses the diagrams |

## License

Licensed under the [Apache License, Version 2.0](https://github.com/Faaux/plantstate/blob/main/LICENSE).

The tests in `tests/boost_msm` are ported from Boost.MSM and are under the Boost Software License 1.0.

## AI-Usage

AI was used to help translate tests (from Boost.MSM) and write documentation. Code is AI-assisted but still sees a human hand.