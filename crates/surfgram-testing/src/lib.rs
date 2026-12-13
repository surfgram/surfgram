//! Test utilities for driving a [`Bot`] without the Telegram network.
//!
//! This is the `surfgram-testing` plugin crate. Enable the `testing` feature of
//! the `surfgram` facade to get it as `surfgram::testing`:
//!
//! ```toml
//! [dev-dependencies]
//! surfgram = { version = "0.1", features = ["testing"] }
//! ```
//!
//! [`MockBot`] queues typed Bot API responses and records every call made by a
//! bot, so handlers can be tested end to end:
//!
//! ```
//! use surfgram_core::ChatType;
//! use surfgram_testing::{chat, message, update, MockBot};
//!
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() {
//! let bot = MockBot::new();
//! let chat = chat(1_i64, ChatType::Private);
//! bot.on_send_message(message(chat.clone(), 0_i32, 2_i64).text("Hello!"));
//!
//! let incoming = message(chat, 0_i32, 1_i64).text("/start");
//! bot.dispatch(update(1_i32).message(incoming)).await;
//! # }
//! ```

extern crate surfgram_core as surfgram;

mod mock;

pub use mock::{Call, MockTransport};

use serde::de::DeserializeOwned;
use serde::Serialize;
use std::sync::{Arc, Mutex, OnceLock};
use surfgram::methods::ApiMethod;
use surfgram::runtime::{set_default_transport, Transport};
use surfgram::{Bot, Update};

fn test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// Test bot with queued API responses and recorded calls.
///
/// This is the main entry point for unit-testing handlers without Telegram.
#[derive(Clone)]
pub struct MockBot {
    bot: Bot,
    transport: MockTransport,
}

impl MockBot {
    /// Creates a bot backed by a fresh mock transport.
    pub fn new() -> Self {
        let transport = MockTransport::new();
        Self::from_transport(transport)
    }

    /// Creates a bot backed by an existing mock transport.
    ///
    /// This is an edge-case escape hatch; most tests should use [`MockBot::new`].
    pub fn from_transport(transport: MockTransport) -> Self {
        let t: Arc<dyn Transport> = Arc::new(transport.clone());
        set_default_transport(t.clone());
        Self {
            bot: Bot::with_transport(t),
            transport,
        }
    }

    /// Wraps an already configured [`Bot`] and a mock transport.
    ///
    /// The bot must have been created with the same transport; this constructor
    /// does not replace it.
    pub fn with_bot(bot: Bot, transport: MockTransport) -> Self {
        let t: Arc<dyn Transport> = Arc::new(transport.clone());
        set_default_transport(t);
        Self { bot, transport }
    }

    /// Inserts typed state (same as [`Bot::state`]).
    pub fn state<T: Send + Sync + 'static>(mut self, value: T) -> Self {
        self.bot = self.bot.state(value);
        self
    }

    /// Access the underlying bot (to add state, plugins, runtime config).
    pub fn bot(&mut self) -> &mut Bot {
        &mut self.bot
    }

    /// Returns a configured bot by value.
    pub fn into_bot(self) -> Bot {
        self.bot
    }

    /// Low-level transport escape hatch for edge cases.
    pub fn transport(&self) -> &MockTransport {
        &self.transport
    }

    /// Queue a typed API response for the next call to `M` (low-level typed escape hatch).
    pub fn answer<M>(&self, response: M::Response) -> &Self
    where
        M: ApiMethod,
        M::Response: Serialize,
    {
        self.transport.answer::<M>(response);
        self
    }

    /// Alias for [`answer`](Self::answer).
    pub fn on<M>(&self, response: M::Response) -> &Self
    where
        M: ApiMethod,
        M::Response: Serialize,
    {
        self.answer::<M>(response)
    }

    /// Dispatches an update and waits for handlers to finish.
    // The lock deliberately spans the dispatch: it serialises tests that share
    // the process-wide default transport.
    #[allow(clippy::await_holding_lock)]
    pub async fn dispatch(&self, update: impl Into<Update>) -> bool {
        let _guard = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        set_default_transport(Arc::new(self.transport.clone()) as Arc<dyn Transport>);
        self.bot.dispatch(update.into()).await.join().await
    }

    /// Alias for [`dispatch`](Self::dispatch).
    pub async fn handle(&self, update: impl Into<Update>) -> bool {
        self.dispatch(update).await
    }

    /// All recorded calls.
    pub fn calls(&self) -> Vec<Call> {
        self.transport.calls()
    }

    /// Returns the last recorded call for method `M`, decoded as typed params (escape hatch).
    pub fn last<M>(&self) -> Option<M>
    where
        M: ApiMethod + DeserializeOwned,
    {
        self.transport.last::<M>()
    }

    /// Returns the last recorded call for method `M`, panicking if missing/invalid (escape hatch).
    pub fn expect<M>(&self) -> M
    where
        M: ApiMethod + DeserializeOwned,
    {
        self.transport.expect::<M>()
    }
}

include!(concat!(env!("OUT_DIR"), "/testing/testing_api_on.rs"));
include!(concat!(env!("OUT_DIR"), "/testing/testing_api_inspect.rs"));
include!(concat!(env!("OUT_DIR"), "/testing/testing_fixtures.rs"));

impl Default for MockBot {
    fn default() -> Self {
        Self::new()
    }
}

/// Backward-compatible alias for earlier draft name.
pub type TestBot = MockBot;

/// Builds a value using `Default` and then applies a closure.
pub fn build<T: Default>(f: impl FnOnce(&mut T)) -> T {
    let mut value = T::default();
    f(&mut value);
    value
}

/// Shortcut: deserialize a typed API response/value from JSON for mocks.
pub fn json<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> T {
    serde_json::from_value(value).expect("testing::json: invalid value")
}
