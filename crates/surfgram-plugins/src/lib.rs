//! Bundled plugins for surfgram.
//!
//! * [`fsm`]: finite-state machines per user/chat (`Flow`, `#[derive(Fsm)]`, `#[on_state]`).
//!
//! A plugin is a normal crate: it implements [`surfgram::Plugin`] if it has anything
//! to set up, [`surfgram::FromContext`] for the types handlers can ask for, and may
//! ship macros made with `surfgram-macro-kit`. See `fsm` for a complete example.

pub mod fsm;

pub use fsm::{Flow, Fsm, FsmPlugin, FsmStorage, Key, MemoryStorage, Scope};
