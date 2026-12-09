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
//! # Production notes
//!
//! - Both polling and webhooks drain in-flight handlers on shutdown.
//! - HTTP requests have configurable timeouts, retries and exponential backoff.
//! - Webhooks verify `X-Telegram-Bot-Api-Secret-Token` in constant time and
//!   answer `503` when the configured update limit is reached.
//! - Use [`testing::MockTransport`] to drive handlers without the network.

mod client;
mod media;
mod path;
pub mod runtime;
pub mod testing;
mod transport;
mod updates;

include!(concat!(env!("OUT_DIR"), "/api.rs"));

pub use bot::{Api, Bot};
pub use errors::*;
pub use media::download::{Download, HasFile};
pub use media::upload::{Attachment, Upload};
pub use path::{Captures, Path, PathRejection};
pub use runtime::{BoxFuture, Context, Error, FromState, RuntimeConfig, State, Transport};
pub use surfgram_macros::*;
pub use transport::http::{HttpConfig, HttpTransport, HttpTransportBuilder};
pub use types::*;
pub use updates::dispatch::{DispatchHandle, Dispatcher, Handler, HandlerFuture, TaskTracker};
pub use updates::long_polling::Polling;
pub use updates::middleware::{Middleware, MiddlewareFuture, MiddlewareResult};
pub use updates::webhooks::{Webhook, WebhookServer};

#[doc(hidden)]
pub mod __private {
    pub use inventory;
    pub use tokio;
    pub use tracing;
}
