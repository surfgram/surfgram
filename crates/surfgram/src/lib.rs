//! Surfgram: a typed Telegram Bot API framework.
//!
//! ```no_run
//! use surfgram::{Bot, Message};
//!
//! #[surfgram::on_message("/start")]
//! async fn start(message: Message) -> Result<(), surfgram::Error> {
//!     message.send_message("Hello world!").await?;
//!     Ok(())
//! }
//!
//! #[surfgram::bot]
//! async fn main() -> Result<(), surfgram::Error> {
//!     let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");
//!     Bot::new(token).start_polling().await?;
//!     Ok(())
//! }
//! ```
//!
//! Plugins are enabled with Cargo features (`fsm`, `middleware`, `callback-codec`,
//! `formatting`, `testing`). Enabling a feature links the plugin; it installs
//! itself on new bots. Use `Bot::plugin(...)` only when you need custom config.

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
