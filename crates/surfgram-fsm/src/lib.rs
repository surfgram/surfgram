//! Finite-state machines for surfgram.
//!
//! Plugin crate behind the `fsm` feature (or as a direct dependency).
//! Provides `#[derive(Fsm)]`, `Flow<T>`, and `#[on_state(...)]`.
//!
//! By default states are stored in memory and keyed by user. Configure with
//! `Bot::new(token).plugin(FsmPlugin::new().scope(...))` when needed.
//!
//! Storages:
//! - [`MemoryStorage`] (default, in-memory)
//! - [`SqliteStorage`] (SQLite, persistent, feature `sqlite-storage`)
//! - [`RedisStorage`] (Redis, persistent, feature `redis-storage`)

extern crate self as surfgram_fsm;
extern crate surfgram_core as surfgram;

mod fsm;

#[cfg(feature = "redis-storage")]
pub use fsm::RedisStorage;
#[cfg(feature = "sqlite-storage")]
pub use fsm::SqliteStorage;
pub use fsm::{Flow, Fsm, FsmPlugin, FsmStorage, Key, MemoryStorage, Scope};
pub use surfgram_fsm_derive::{on_state, Fsm};

#[doc(hidden)]
pub mod __private {
    pub use serde_json;
}

// Registers the default FSM configuration when the crate is linked.
// A user-provided `FsmPlugin` installed later replaces these defaults.
fn install_default_fsm(bot: &::surfgram::Bot) {
    let _ = ::std::clone::Clone::clone(bot).plugin(FsmPlugin::new());
}

inventory::submit! {
    ::surfgram::CompileTimePlugin::new("fsm", install_default_fsm)
}
