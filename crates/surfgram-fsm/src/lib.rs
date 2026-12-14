//! Finite-state machines for surfgram.
//!
//! Plugin crate behind the `fsm` feature (or as a direct dependency).
//! Provides `#[derive(Fsm)]`, `Flow<T>`, and `#[on_state(...)]`.
//!
//! By default states are stored in memory and keyed by user. Configure with
//! `Bot::new(token).plugin(FsmPlugin::new().scope(...))` when needed.

extern crate self as surfgram_fsm;
extern crate surfgram_core as surfgram;

mod fsm;

pub use fsm::{Flow, Fsm, FsmPlugin, FsmStorage, Key, MemoryStorage, Scope};
pub use surfgram_fsm_derive::{on_state, Fsm};

// Registers the default FSM configuration when the crate is linked.
// A user-provided `FsmPlugin` installed later replaces these defaults.
fn install_default_fsm(bot: &::surfgram::Bot) {
    let _ = ::std::clone::Clone::clone(bot).plugin(FsmPlugin::new());
}

inventory::submit! {
    ::surfgram::CompileTimePlugin::new("fsm", install_default_fsm)
}
