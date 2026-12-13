//! Finite-state machines.
//!
//! ```ignore
//! use surfgram_fsm::*;
//!
//! #[derive(Fsm)]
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
//! #[on_state(Registration::Age { name })]
//! async fn age(message: Message, flow: Flow<Registration>) { /* `name` is bound */ }
//! ```
//!
//! Without configuration states live in memory and belong to a user. To change
//! that, configure the plugin while the bot is built:
//! `Bot::new(token).plugin(FsmPlugin::new().scope(Scope::ChatUser))`.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use surfgram::{Bot, BoxFuture, Context, FromContext, Plugin, Update};

/// A state machine: an enum whose variants are the states. Derive it with `#[derive(Fsm)]`.
pub trait Fsm: Sized + Send + Sync + 'static {
    /// A copy of the state (the derive clones the fields of the variant).
    fn duplicate(&self) -> Self;
}

/// Who a state belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub chat: Option<i64>,
    pub user: i64,
}

/// Which parts of an update identify a conversation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    /// One state per user, wherever they write (the default).
    #[default]
    User,
    /// One state per chat, shared by everyone in it.
    Chat,
    /// One state per user in each chat.
    ChatUser,
}

impl Scope {
    /// The key for the sender and chat of `update`, if it has what the scope needs.
    pub fn key(self, update: &Update) -> Option<Key> {
        let (chat, user) = conversation(update)?;
        match self {
            Scope::User => Some(Key {
                chat: None,
                user: user?,
            }),
            Scope::Chat => Some(Key {
                chat: Some(chat?),
                user: 0,
            }),
            Scope::ChatUser => Some(Key {
                chat: Some(chat?),
                user: user?,
            }),
        }
    }
}

/// `(chat id, user id)` of the one object an update carries (`message`,
/// `callback_query`, ...), found by shape: `from.id`, `chat.id` or `message.chat.id`.
fn conversation(update: &Update) -> Option<(Option<i64>, Option<i64>)> {
    let value = serde_json::to_value(update).ok()?;
    let (_, body) = value
        .as_object()?
        .iter()
        .find(|(name, _)| name.as_str() != "update_id")?;
    let user = body.pointer("/from/id").and_then(|v| v.as_i64());
    let chat = body
        .pointer("/chat/id")
        .or_else(|| body.pointer("/message/chat/id"))
        .and_then(|v| v.as_i64());
    Some((chat, user))
}

/// Where states are kept. Implement it to use a database.
pub trait FsmStorage: Send + Sync + 'static {
    fn get(&self, key: Key, state: TypeId) -> BoxFuture<'_, Option<Arc<dyn Any + Send + Sync>>>;
    fn set(&self, key: Key, state: TypeId, value: Arc<dyn Any + Send + Sync>) -> BoxFuture<'_, ()>;
    fn clear(&self, key: Key, state: TypeId) -> BoxFuture<'_, ()>;
}

/// States in memory (lost on restart).
#[derive(Default)]
pub struct MemoryStorage {
    states: Mutex<HashMap<(Key, TypeId), Arc<dyn Any + Send + Sync>>>,
}

impl FsmStorage for MemoryStorage {
    fn get(&self, key: Key, state: TypeId) -> BoxFuture<'_, Option<Arc<dyn Any + Send + Sync>>> {
        Box::pin(async move {
            self.states
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&(key, state))
                .cloned()
        })
    }

    fn set(&self, key: Key, state: TypeId, value: Arc<dyn Any + Send + Sync>) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.states
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert((key, state), value);
        })
    }

    fn clear(&self, key: Key, state: TypeId) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.states
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&(key, state));
        })
    }
}

/// What the plugin stores in the bot's extensions.
struct Config {
    storage: Arc<dyn FsmStorage>,
    scope: Scope,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            storage: Arc::new(MemoryStorage::default()),
            scope: Scope::default(),
        }
    }
}

/// Configures the state machines. Optional: without it states live in memory and
/// belong to a user.
pub struct FsmPlugin {
    storage: Arc<dyn FsmStorage>,
    scope: Scope,
}

impl FsmPlugin {
    pub fn new() -> Self {
        Self {
            storage: Arc::new(MemoryStorage::default()),
            scope: Scope::default(),
        }
    }

    pub fn storage(mut self, storage: impl FsmStorage) -> Self {
        self.storage = Arc::new(storage);
        self
    }

    pub fn scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }
}

impl Default for FsmPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for FsmPlugin {
    fn install(&self, bot: &Bot) {
        bot.extensions().insert(Config {
            storage: self.storage.clone(),
            scope: self.scope,
        });
    }

    fn id(&self) -> Option<&'static str> {
        Some("fsm")
    }
}

/// The current state of the conversation, and the way to change it.
/// Ask for it in a handler: `flow: Flow<Registration>`.
pub struct Flow<S: Fsm> {
    storage: Arc<dyn FsmStorage>,
    key: Key,
    current: Option<Arc<S>>,
}

impl<S: Fsm> Flow<S> {
    /// The state as it was when the update arrived; `None` if there is none yet.
    pub fn state(&self) -> Option<&S> {
        self.current.as_deref()
    }

    /// An owned copy of [`state`](Self::state).
    pub fn snapshot(&self) -> Option<S> {
        self.current.as_ref().map(|state| state.duplicate())
    }

    pub async fn set(&self, state: S) {
        self.storage
            .set(self.key, TypeId::of::<S>(), Arc::new(state))
            .await;
    }

    /// Leaves the state machine.
    pub async fn clear(&self) {
        self.storage.clear(self.key, TypeId::of::<S>()).await;
    }
}

impl<S: Fsm> FromContext for Flow<S> {
    fn from_context(ctx: &Context) -> BoxFuture<'_, Option<Self>> {
        Box::pin(async move {
            let config = ctx.extensions().get_or_insert_with(Config::default);
            let key = config.scope.key(ctx.update())?;
            let current = config
                .storage
                .get(key, TypeId::of::<S>())
                .await
                .and_then(|state| state.downcast::<S>().ok());
            Some(Flow {
                storage: config.storage.clone(),
                key,
                current,
            })
        })
    }
}
