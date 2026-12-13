//! Finite-state machines for surfgram.
//!
//! This is a plugin crate. Enable the `fsm` feature on the `surfgram` facade
//! (or depend on this crate directly); the plugin installs itself when the
//! crate is linked, so a bot gets working state machines without an explicit
//! `Bot::plugin` call:
//!
//! ```ignore
//! #[derive(surfgram::Fsm, Clone)]
//! enum Registration {
//!     Name,
//!     Age { name: String },
//! }
//!
//! #[surfgram::on_message("/start")]
//! async fn start(message: Message, flow: Flow<Registration>) {
//!     flow.set(Registration::Name).await;
//! }
//!
//! #[surfgram::on_state(Registration::Age { name })]
//! async fn age(message: Message, flow: Flow<Registration>) { /* `name` is bound */ }
//! ```
//!
//! Without configuration states live in memory and belong to a user. To change
//! that, configure the plugin while the bot is built:
//! `Bot::new(token).plugin(FsmPlugin::new().scope(Scope::ChatUser))`.
//!
//! The derive macros live in `surfgram-fsm-derive` and are re-exported here so a
//! single `use surfgram_fsm::*` is enough.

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
