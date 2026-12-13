//! Common imports for surfgram bots.

pub use crate::types::*;
pub use crate::{
    Api, ApiError, Attachment, Bot, BoxFuture, Captures, Context, DispatchHandle, Dispatcher,
    Download, Error, Extensions, FromContext, FromState, Handler, HandlerFuture, HttpConfig,
    HttpTransport, HttpTransportBuilder, Path, PathRejection, Plugin, PluginFlow, Polling,
    RuntimeConfig, State, TaskTracker, Transport, Upload, Webhook, WebhookServer,
};

pub use crate::bot;

include!(concat!(env!("OUT_DIR"), "/api/prelude_exports.rs"));

#[cfg(feature = "formatting")]
pub use surfgram_formatting::prelude::*;
