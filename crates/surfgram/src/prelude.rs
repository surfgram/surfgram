//! Common imports for surfgram bots.

pub use crate::types::*;
pub use crate::{
    Api, ApiError, Attachment, Bot, BoxFuture, Captures, Context, DispatchHandle, Dispatcher,
    Download, Error, Extensions, FromContext, FromState, Handler, HandlerFuture, HttpConfig,
    HttpTransport, HttpTransportBuilder, Middleware, MiddlewareFuture, MiddlewareResult, Path,
    PathRejection, Plugin, Polling, RuntimeConfig, State, TaskTracker, Transport, Upload, Webhook,
    WebhookServer,
};

pub use crate::{bot, middleware};

include!(concat!(env!("OUT_DIR"), "/api/prelude_exports.rs"));

pub use surfgram_utils::prelude::*;
