//! Surfgram: an elegant Telegram Bot framework.
//!
//! # Quick start
//!
//! ```no_run
//! use surfgram::{Bot, Message};
//!
//! #[surfgram::on_message("/start")]
//! async fn start_cmd(message: Message) -> Result<(), surfgram::Error> {
//!     message.send_message("Hello world!").await?;
//!     Ok(())
//! }
//!
//! #[surfgram::bot]
//! async fn main() -> Result<(), surfgram::Error> {
//!     Bot::new("TOKEN")
//!         .max_concurrent_updates(64)
//!         .max_concurrent_handlers(256)
//!         .shutdown_timeout(std::time::Duration::from_secs(10))
//!         .start_polling()
//!         .await?;
//!     Ok(())
//! }
//! ```
//!
//! # Plugins as features
//!
//! The runtime lives in [`surfgram-core`](https://docs.rs/surfgram-core); this
//! crate re-exports it and wires the plugin crates behind Cargo features:
//!
//! ```toml
//! [dependencies]
//! surfgram = { version = "0.1", features = ["fsm", "middleware", "testing"] }
//! ```
//!
//! Enabling a feature links its plugin, and a linked plugin installs itself on
//! every new [`Bot`]. There is no `Bot::plugin` call to forget; passing the
//! plugin explicitly only overrides the defaults.
//!
//! | Feature | Crate | Re-export |
//! | --- | --- | --- |
//! | `formatting` (default) | `surfgram-formatting` | `formatting` |
//! | `fsm` | `surfgram-fsm` | `fsm`, `Fsm`, `on_state` |
//! | `middleware` | `surfgram-middleware` | `middleware` |
//! | `callback-codec` | `surfgram-callback-codec` | `callback_codec`, `CallbackData` |
//! | `testing` | `surfgram-testing` | `testing` |
//!
//! The plugin crates can also be depended on directly; their macros then expand
//! to the direct dependency instead of the re-export.

pub use surfgram_core::*;

/// Compile-time finite-state machines.
#[cfg(feature = "fsm")]
pub use surfgram_fsm as fsm;
#[cfg(feature = "fsm")]
pub use surfgram_fsm::{on_state, Fsm};

/// Compile-time middleware and typed injection.
#[cfg(feature = "middleware")]
pub use surfgram_middleware as middleware;
#[cfg(feature = "middleware")]
pub use surfgram_middleware::middleware;

/// Typed, compact `callback_data` encoding.
#[cfg(feature = "callback-codec")]
pub use surfgram_callback_codec as callback_codec;
#[cfg(feature = "callback-codec")]
pub use surfgram_callback_codec::CallbackData;

/// A bot driven by queued responses instead of the Telegram network.
#[cfg(feature = "testing")]
pub use surfgram_testing as testing;
