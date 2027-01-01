//! The pure state machine contract every aidp machine implements.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

/// The result of one `advance`: the new state and its effects, or a rejection.
pub type Transition<M> =
    Result<(<M as Machine>::State, Vec<<M as Machine>::Effect>), <M as Machine>::Reject>;

/// A pure state machine: an event turns a state into a new state plus effects, or is rejected.
pub trait Machine {
    type State;
    type Event;
    type Effect;
    type Reject;
    fn advance(state: Self::State, event: Self::Event) -> Transition<Self>;
}
