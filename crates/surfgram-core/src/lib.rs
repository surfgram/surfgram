//! Core runtime, generated Bot API bindings, and plugin machinery for surfgram.
//!
//! Most projects should use the `surfgram` facade crate.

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
pub use surfgram_derive::*;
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
