//! In-memory cache plugin for surfgram bots.
//!
//! Caches messages, callback queries, users, and chats seen in updates.
//!
//! ```ignore
//! use surfgram::{Bot, Message};
//! use surfgram::cache::Cache;
//!
//! #[surfgram::on_message("/last")]
//! async fn last(message: Message, cache: Cache) -> Result<(), surfgram::Error> {
//!     if let Some(prev) = cache.message(message.chat.id, message.message_id - 1) {
//!         let text = prev.text.as_deref().unwrap_or("<no text>");
//!         message.send_message(format!("previous: {text}")).await?;
//!     }
//!     Ok(())
//! }
//! ```

extern crate self as surfgram_cache;
extern crate surfgram_core as surfgram;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use surfgram::{
    Bot, BoxFuture, CallbackQuery, Chat, Context, FromContext, MaybeInaccessibleMessage, Message,
    Plugin, PluginFlow, Update, UpdateCallbackQuery, User,
};

type MsgKey = (i64, i64);

#[derive(Debug)]
struct BoundedMap<K, V> {
    map: HashMap<K, V>,
    order: VecDeque<K>,
    capacity: usize,
}

impl<K: Clone + Eq + std::hash::Hash, V> BoundedMap<K, V> {
    fn new(capacity: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            capacity: capacity.max(1),
        }
    }

    fn insert(&mut self, key: K, value: V) {
        if let std::collections::hash_map::Entry::Occupied(mut e) = self.map.entry(key.clone()) {
            e.insert(value);
            return;
        }
        if self.map.len() >= self.capacity {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }

    fn get(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    fn len(&self) -> usize {
        self.map.len()
    }
}

#[derive(Debug)]
struct Inner {
    messages: Mutex<BoundedMap<MsgKey, Message>>,
    callback_queries: Mutex<BoundedMap<String, CallbackQuery>>,
    users: Mutex<BoundedMap<i64, User>>,
    chats: Mutex<BoundedMap<i64, Chat>>,
}

/// In-memory cache handle. Clone is cheap.
#[derive(Clone, Debug)]
pub struct Cache {
    inner: Arc<Inner>,
}

impl Cache {
    fn new(capacity: usize) -> Self {
        Self {
            inner: Arc::new(Inner {
                messages: Mutex::new(BoundedMap::new(capacity)),
                callback_queries: Mutex::new(BoundedMap::new(capacity)),
                users: Mutex::new(BoundedMap::new(capacity)),
                chats: Mutex::new(BoundedMap::new(capacity)),
            }),
        }
    }

    /// Returns a cached message by chat id and message id.
    pub fn message(&self, chat_id: i64, message_id: i64) -> Option<Message> {
        self.inner
            .messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&(chat_id, message_id))
            .cloned()
    }

    /// Returns a cached callback query by id.
    pub fn callback_query(&self, id: &str) -> Option<CallbackQuery> {
        self.inner
            .callback_queries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id.to_owned())
            .cloned()
    }

    /// Returns `true` if a callback query with this id was seen.
    pub fn seen_callback_query(&self, id: &str) -> bool {
        self.callback_query(id).is_some()
    }

    /// Returns a cached user by id.
    pub fn user(&self, id: i64) -> Option<User> {
        self.inner
            .users
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned()
    }

    /// Returns a cached chat by id.
    pub fn chat(&self, id: i64) -> Option<Chat> {
        self.inner
            .chats
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned()
    }

    /// Number of cached messages.
    pub fn message_count(&self) -> usize {
        self.inner
            .messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    fn record_message(&self, message: &Message) {
        self.inner
            .messages
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((message.chat.id, message.message_id), message.clone());
        self.record_chat(&message.chat);
        if let Some(from) = &message.from {
            self.record_user(from);
        }
        if let Some(chat) = &message.sender_chat {
            self.record_chat(chat);
        }
        if let Some(user) = &message.via_bot {
            self.record_user(user);
        }
        if let Some(user) = &message.sender_business_bot {
            self.record_user(user);
        }
        if let Some(reply) = &message.reply_to_message {
            self.record_message(reply);
        }
    }

    fn record_user(&self, user: &User) {
        self.inner
            .users
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(user.id, user.clone());
    }

    fn record_chat(&self, chat: &Chat) {
        self.inner
            .chats
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(chat.id, chat.clone());
    }

    fn record_callback_query(&self, query: &CallbackQuery) {
        self.inner
            .callback_queries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(query.id.clone(), query.clone());
        self.record_user(&query.from);
        if let MaybeInaccessibleMessage::Message(msg) = &query.message {
            self.record_message(msg);
        }
    }

    fn record_update_callback_query(&self, query: &UpdateCallbackQuery) {
        match query {
            UpdateCallbackQuery::CallbackQuery(q) => self.record_callback_query(q),
            UpdateCallbackQuery::BusinessCallbackQuery(q) => {
                self.record_user(&q.from);
                self.record_message(&q.message);
            }
            UpdateCallbackQuery::InlineCallbackQuery(q) => {
                self.record_user(&q.from);
            }
        }
    }

    fn record_update(&self, update: &Update) {
        if let Some(message) = &update.message {
            self.record_message(message);
        }
        if let Some(message) = &update.edited_message {
            self.record_message(message);
        }
        if let Some(message) = &update.channel_post {
            self.record_message(message);
        }
        if let Some(message) = &update.edited_channel_post {
            self.record_message(message);
        }
        if let Some(message) = &update.business_message {
            self.record_message(message);
        }
        if let Some(message) = &update.edited_business_message {
            self.record_message(message);
        }
        if let Some(query) = &update.callback_query {
            self.record_update_callback_query(query.as_ref());
        }
        if let Some(query) = &update.inline_query {
            self.record_user(&query.from);
        }
        if let Some(query) = &update.chosen_inline_result {
            self.record_user(&query.from);
        }
        if let Some(query) = &update.shipping_query {
            self.record_user(&query.from);
        }
        if let Some(query) = &update.pre_checkout_query {
            self.record_user(&query.from);
        }
        if let Some(member) = &update.my_chat_member {
            self.record_chat(&member.chat);
            self.record_user(&member.from);
        }
        if let Some(member) = &update.chat_member {
            self.record_chat(&member.chat);
            self.record_user(&member.from);
        }
        if let Some(request) = &update.chat_join_request {
            self.record_chat(&request.chat);
            self.record_user(&request.from);
        }
        if let Some(reaction) = &update.message_reaction {
            self.record_chat(&reaction.chat);
            if let Some(user) = &reaction.user {
                self.record_user(user);
            }
        }
        if let Some(reaction) = &update.message_reaction_count {
            self.record_chat(&reaction.chat);
        }
        if let Some(answer) = &update.poll_answer {
            if let Some(user) = &answer.user {
                self.record_user(user);
            }
            if let Some(chat) = &answer.voter_chat {
                self.record_chat(chat);
            }
        }
    }
}

/// Plugin that caches messages, callback queries, users, and chats from updates.
#[derive(Debug, Clone)]
pub struct CachePlugin {
    capacity: usize,
}

impl CachePlugin {
    /// Creates a cache plugin with default capacity (1024 entries per map).
    pub fn new() -> Self {
        Self { capacity: 1024 }
    }

    /// Sets max entries per cache map.
    pub fn capacity(mut self, capacity: usize) -> Self {
        self.capacity = capacity.max(1);
        self
    }
}

impl Default for CachePlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for CachePlugin {
    fn install(&self, bot: &Bot) {
        bot.extensions().insert(Cache::new(self.capacity));
    }

    fn before_update<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, PluginFlow> {
        Box::pin(async move {
            if let Some(cache) = ctx.bot().extensions().get::<Cache>() {
                cache.record_update(ctx.update());
            }
            PluginFlow::Continue
        })
    }

    fn id(&self) -> Option<&'static str> {
        Some("cache")
    }
}

impl FromContext for Cache {
    fn from_context(ctx: &Context) -> BoxFuture<'_, Option<Self>> {
        Box::pin(async move { ctx.bot().extensions().get::<Cache>().map(|c| (*c).clone()) })
    }
}

fn install_default_cache(bot: &surfgram::Bot) {
    let _ = std::clone::Clone::clone(bot).plugin(CachePlugin::new());
}

inventory::submit! {
    surfgram::CompileTimePlugin::new("cache", install_default_cache)
}
