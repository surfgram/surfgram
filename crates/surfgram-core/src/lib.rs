//! Core of the surfgram Telegram Bot framework.
//!
//! This crate holds the runtime, the generated Bot API bindings and the plugin
//! machinery. Bots normally depend on the `surfgram` facade instead: it
//! re-exports this crate and exposes the plugin crates behind Cargo features.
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

#[cfg(feature = "formatting")]
mod bridge;
mod client;
mod media;
mod path;
pub mod plugin;
pub mod prelude;
pub mod runtime;
mod transport;
mod updates;

include!(concat!(env!("OUT_DIR"), "/api.rs"));

pub use bot::{Api, Bot};
pub use errors::*;
pub use media::download::{Download, HasFile};
pub use media::upload::{Attachment, Upload};
pub use path::{Captures, Path, PathRejection};
pub use plugin::{CompileTimePlugin, Extensions, FromContext, Plugin, PluginFlow};
pub use runtime::{BoxFuture, Context, Error, FromState, RuntimeConfig, State, Transport};
pub use surfgram_macros::*;
pub use transport::http::{HttpConfig, HttpTransport, HttpTransportBuilder};
pub use types::*;
pub use updates::dispatch::{DispatchHandle, Dispatcher, Handler, HandlerFuture, TaskTracker};
pub use updates::long_polling::Polling;
pub use updates::webhooks::{Webhook, WebhookServer};

/// Rich formatting helpers: fluent HTML, MarkdownV2 and message entities.
#[cfg(feature = "formatting")]
pub use surfgram_formatting as formatting;

#[doc(hidden)]
pub mod __private {
    pub use crate::plugin::matches_pattern;
    pub use inventory;
    pub use tokio;
    pub use tracing;
}
