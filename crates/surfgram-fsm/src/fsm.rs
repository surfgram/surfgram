use std::any::{Any, TypeId};
use std::collections::HashMap;
#[cfg(feature = "sqlite-storage")]
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use surfgram::{Bot, BoxFuture, Context, FromContext, Plugin, Update};

/// A state machine: an enum whose variants are the states. Derive it with `#[derive(Fsm)]`.
pub trait Fsm: Sized + Send + Sync + 'static {
    /// A copy of the state (the derive clones the fields of the variant).
    fn duplicate(&self) -> Self;

    /// Stable state-machine name used by serialized storages.
    fn state_name() -> &'static str
    where
        Self: Sized,
    {
        std::any::type_name::<Self>()
    }

    /// JSON encoding for serialized storages (file/redis/custom).
    fn to_json(&self) -> Option<serde_json::Value> {
        None
    }

    /// JSON decoding for serialized storages (file/redis/custom).
    fn from_json(_value: serde_json::Value) -> Option<Self>
    where
        Self: Sized,
    {
        None
    }
}

/// Who a state belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub chat: Option<i64>,
    pub user: i64,
}

impl Key {
    #[allow(dead_code)]
    fn storage_key(&self, name: &str) -> String {
        format!(
            "surfgram:fsm:{}:{}:{}",
            self.chat
                .map(|v| v.to_string())
                .unwrap_or_else(|| "_".into()),
            self.user,
            name
        )
    }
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
    let user = body
        .pointer("/from/id")
        .or_else(|| body.pointer("/user/id"))
        .and_then(|v| v.as_i64());
    let chat = body
        .pointer("/chat/id")
        .or_else(|| body.pointer("/message/chat/id"))
        .or_else(|| body.pointer("/voter_chat/id"))
        .or_else(|| body.pointer("/user_chat_id"))
        .and_then(|v| v.as_i64());
    Some((chat, user))
}

/// Where states are kept. Implement it to use a database.
pub trait FsmStorage: Send + Sync + 'static {
    fn get(
        &self,
        key: Key,
        state: TypeId,
    ) -> BoxFuture<'_, Result<Option<Arc<dyn Any + Send + Sync>>, String>>;
    fn set(
        &self,
        key: Key,
        state: TypeId,
        value: Arc<dyn Any + Send + Sync>,
    ) -> BoxFuture<'_, Result<(), String>>;
    fn clear(&self, key: Key, state: TypeId) -> BoxFuture<'_, Result<(), String>>;

    /// JSON path for persistent storages. Return `true` from [`uses_json`](Self::uses_json)
    /// when implementing these.
    fn get_json(
        &self,
        _key: Key,
        _name: &'static str,
    ) -> BoxFuture<'_, Result<Option<serde_json::Value>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn set_json(
        &self,
        _key: Key,
        _name: &'static str,
        _value: serde_json::Value,
    ) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
    fn clear_json(&self, _key: Key, _name: &'static str) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
    /// Atomic compare-and-set for JSON storages. Default is non-atomic.
    fn cas_set_json(
        &self,
        key: Key,
        name: &'static str,
        expected: Option<serde_json::Value>,
        value: serde_json::Value,
    ) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            let actual = self.get_json(key, name).await?;
            if actual != expected {
                return Err("fsm state changed concurrently".to_string());
            }
            self.set_json(key, name, value).await
        })
    }
    /// Atomic compare-and-clear for JSON storages. Default is non-atomic.
    fn cas_clear_json(
        &self,
        key: Key,
        name: &'static str,
        expected: Option<serde_json::Value>,
    ) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            let actual = self.get_json(key, name).await?;
            if actual != expected {
                return Err("fsm state changed concurrently".to_string());
            }
            self.clear_json(key, name).await
        })
    }
    /// Whether this storage uses the JSON path (`to_json`/`from_json`) instead of in-memory `Any`.
    fn uses_json(&self) -> bool {
        false
    }
}

/// States in memory (lost on restart).
#[derive(Default)]
pub struct MemoryStorage {
    states: Mutex<HashMap<(Key, TypeId), Arc<dyn Any + Send + Sync>>>,
}

impl FsmStorage for MemoryStorage {
    fn get(
        &self,
        key: Key,
        state: TypeId,
    ) -> BoxFuture<'_, Result<Option<Arc<dyn Any + Send + Sync>>, String>> {
        Box::pin(async move {
            Ok(self
                .states
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&(key, state))
                .cloned())
        })
    }

    fn set(
        &self,
        key: Key,
        state: TypeId,
        value: Arc<dyn Any + Send + Sync>,
    ) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.states
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert((key, state), value);
            Ok(())
        })
    }

    fn clear(&self, key: Key, state: TypeId) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            self.states
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&(key, state));
            Ok(())
        })
    }
}

/// SQLite-backed JSON storage (persistent, local).
///
/// Requires the sqlite-storage feature. Stores states as JSON strings in SQLite.
/// Requires Fsm::to_json/from_json to be implemented (or generated) for the state type.
#[cfg(feature = "sqlite-storage")]
#[derive(Clone, Debug)]
pub struct SqliteStorage {
    path: PathBuf,
}

#[cfg(feature = "sqlite-storage")]
impl SqliteStorage {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let this = Self { path: path.into() };
        if let Err(err) = this.init() {
            tracing::warn!(error = %err, "sqlite fsm init failed");
        }
        this
    }

    pub fn try_new(path: impl Into<PathBuf>) -> Result<Self, rusqlite::Error> {
        let this = Self { path: path.into() };
        this.init()?;
        Ok(this)
    }

    fn init(&self) -> Result<(), rusqlite::Error> {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = rusqlite::Connection::open(&self.path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS surfgram_fsm (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );",
        )?;
        Ok(())
    }
}

#[cfg(feature = "sqlite-storage")]
impl FsmStorage for SqliteStorage {
    fn get(
        &self,
        _key: Key,
        _state: TypeId,
    ) -> BoxFuture<'_, Result<Option<Arc<dyn Any + Send + Sync>>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn set(
        &self,
        _key: Key,
        _state: TypeId,
        _value: Arc<dyn Any + Send + Sync>,
    ) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
    fn clear(&self, _key: Key, _state: TypeId) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
    fn uses_json(&self) -> bool {
        true
    }
    fn get_json(
        &self,
        key: Key,
        name: &'static str,
    ) -> BoxFuture<'_, Result<Option<serde_json::Value>, String>> {
        let path_key = key.storage_key(name);
        let path = self.path.clone();
        Box::pin(async move {
            let raw = tokio::task::spawn_blocking(move || -> Result<Option<String>, String> {
                let conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
                let mut stmt = conn
                    .prepare("SELECT value FROM surfgram_fsm WHERE key = ?1")
                    .map_err(|e| e.to_string())?;
                match stmt.query_row([path_key], |row| row.get::<_, String>(0)) {
                    Ok(raw) => Ok(Some(raw)),
                    Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                    Err(err) => Err(err.to_string()),
                }
            })
            .await
            .map_err(|e| e.to_string())??;
            match raw {
                Some(raw) => serde_json::from_str(&raw)
                    .map(Some)
                    .map_err(|e| format!("sqlite fsm decode failed: {e}")),
                None => Ok(None),
            }
        })
    }
    fn set_json(
        &self,
        key: Key,
        name: &'static str,
        value: serde_json::Value,
    ) -> BoxFuture<'_, Result<(), String>> {
        let path_key = key.storage_key(name);
        let path = self.path.clone();
        Box::pin(async move {
            let raw = serde_json::to_string(&value).map_err(|e| e.to_string())?;
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
                conn.execute(
                    "INSERT INTO surfgram_fsm(key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    (path_key, raw),
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })
            .await
            .map_err(|e| e.to_string())?
        })
    }
    fn clear_json(&self, key: Key, name: &'static str) -> BoxFuture<'_, Result<(), String>> {
        let path_key = key.storage_key(name);
        let path = self.path.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
                conn.execute("DELETE FROM surfgram_fsm WHERE key = ?1", [path_key])
                    .map_err(|e| e.to_string())?;
                Ok(())
            })
            .await
            .map_err(|e| e.to_string())?
        })
    }

    fn cas_set_json(
        &self,
        key: Key,
        name: &'static str,
        expected: Option<serde_json::Value>,
        value: serde_json::Value,
    ) -> BoxFuture<'_, Result<(), String>> {
        let path_key = key.storage_key(name);
        let path = self.path.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let mut conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
                let tx = conn
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                    .map_err(|e| e.to_string())?;
                let actual: Option<String> = match tx.query_row(
                    "SELECT value FROM surfgram_fsm WHERE key = ?1",
                    rusqlite::params![&path_key],
                    |row| row.get::<_, String>(0),
                ) {
                    Ok(v) => Ok(Some(v)),
                    Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                    Err(e) => Err(e.to_string()),
                }?;
                let actual_json = match actual {
                    Some(raw) => Some(
                        serde_json::from_str::<serde_json::Value>(&raw)
                            .map_err(|e| format!("sqlite fsm decode failed: {e}"))?,
                    ),
                    None => None,
                };
                if actual_json != expected {
                    return Err("fsm state changed concurrently".to_string());
                }
                let raw = serde_json::to_string(&value).map_err(|e| e.to_string())?;
                tx.execute(
                    "INSERT OR REPLACE INTO surfgram_fsm(key, value) VALUES (?1, ?2)",
                    rusqlite::params![path_key, raw],
                )
                .map_err(|e| e.to_string())?;
                tx.commit().map_err(|e| e.to_string())?;
                Ok(())
            })
            .await
            .map_err(|e| e.to_string())??;
            Ok(())
        })
    }

    fn cas_clear_json(
        &self,
        key: Key,
        name: &'static str,
        expected: Option<serde_json::Value>,
    ) -> BoxFuture<'_, Result<(), String>> {
        let path_key = key.storage_key(name);
        let path = self.path.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let mut conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
                let tx = conn
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                    .map_err(|e| e.to_string())?;
                let actual: Option<String> = match tx.query_row(
                    "SELECT value FROM surfgram_fsm WHERE key = ?1",
                    rusqlite::params![&path_key],
                    |row| row.get::<_, String>(0),
                ) {
                    Ok(v) => Ok(Some(v)),
                    Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                    Err(e) => Err(e.to_string()),
                }?;
                let actual_json = match actual {
                    Some(raw) => Some(
                        serde_json::from_str::<serde_json::Value>(&raw)
                            .map_err(|e| format!("sqlite fsm decode failed: {e}"))?,
                    ),
                    None => None,
                };
                if actual_json != expected {
                    return Err("fsm state changed concurrently".to_string());
                }
                tx.execute(
                    "DELETE FROM surfgram_fsm WHERE key = ?1",
                    rusqlite::params![path_key],
                )
                .map_err(|e| e.to_string())?;
                tx.commit().map_err(|e| e.to_string())?;
                Ok(())
            })
            .await
            .map_err(|e| e.to_string())??;
            Ok(())
        })
    }
}

/// Redis-backed JSON storage (persistent, shared).
///
/// Requires the `redis-storage` feature. Stores states as JSON strings in Redis.
/// Requires `Fsm::to_json/from_json` to be implemented (or generated) for the state type.
#[cfg(feature = "redis-storage")]
#[derive(Clone)]
pub struct RedisStorage {
    client: redis::Client,
    prefix: String,
}

#[cfg(feature = "redis-storage")]
impl RedisStorage {
    pub fn new(client: redis::Client) -> Self {
        Self {
            client,
            prefix: "surfgram:fsm".to_string(),
        }
    }

    pub fn from_url(url: impl AsRef<str>) -> Result<Self, redis::RedisError> {
        Ok(Self::new(redis::Client::open(url.as_ref())?))
    }

    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = prefix.into();
        self
    }

    fn redis_key(&self, key: Key, name: &str) -> String {
        format!(
            "{}:{}:{}:{}",
            self.prefix,
            key.chat
                .map(|v| v.to_string())
                .unwrap_or_else(|| "_".into()),
            key.user,
            name
        )
    }
}

#[cfg(feature = "redis-storage")]
impl FsmStorage for RedisStorage {
    fn get(
        &self,
        _key: Key,
        _state: TypeId,
    ) -> BoxFuture<'_, Result<Option<Arc<dyn Any + Send + Sync>>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn set(
        &self,
        _key: Key,
        _state: TypeId,
        _value: Arc<dyn Any + Send + Sync>,
    ) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
    fn clear(&self, _key: Key, _state: TypeId) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }
    fn uses_json(&self) -> bool {
        true
    }
    fn get_json(
        &self,
        key: Key,
        name: &'static str,
    ) -> BoxFuture<'_, Result<Option<serde_json::Value>, String>> {
        let client = self.client.clone();
        let redis_key = self.redis_key(key, name);
        Box::pin(async move {
            let mut conn = client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| e.to_string())?;
            let raw: Option<String> = redis::cmd("GET")
                .arg(&redis_key)
                .query_async(&mut conn)
                .await
                .map_err(|e| e.to_string())?;
            match raw {
                Some(s) => serde_json::from_str(&s)
                    .map(Some)
                    .map_err(|e| format!("redis fsm decode failed: {e}")),
                None => Ok(None),
            }
        })
    }
    fn set_json(
        &self,
        key: Key,
        name: &'static str,
        value: serde_json::Value,
    ) -> BoxFuture<'_, Result<(), String>> {
        let client = self.client.clone();
        let redis_key = self.redis_key(key, name);
        Box::pin(async move {
            let mut conn = client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| e.to_string())?;
            let raw = serde_json::to_string(&value).map_err(|e| e.to_string())?;
            redis::cmd("SET")
                .arg(&redis_key)
                .arg(raw)
                .query_async::<()>(&mut conn)
                .await
                .map_err(|e| e.to_string())
        })
    }
    fn clear_json(&self, key: Key, name: &'static str) -> BoxFuture<'_, Result<(), String>> {
        let client = self.client.clone();
        let redis_key = self.redis_key(key, name);
        Box::pin(async move {
            let mut conn = client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| e.to_string())?;
            redis::cmd("DEL")
                .arg(&redis_key)
                .query_async::<()>(&mut conn)
                .await
                .map_err(|e| e.to_string())
        })
    }

    fn cas_set_json(
        &self,
        key: Key,
        name: &'static str,
        expected: Option<serde_json::Value>,
        value: serde_json::Value,
    ) -> BoxFuture<'_, Result<(), String>> {
        let client = self.client.clone();
        let redis_key = self.redis_key(key, name);
        Box::pin(async move {
            let mut conn = client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| e.to_string())?;
            let expected_json = match &expected {
                Some(v) => serde_json::to_string(v).map_err(|e| e.to_string())?,
                None => String::new(),
            };
            let value_json = serde_json::to_string(&value).map_err(|e| e.to_string())?;
            let script = redis::Script::new(
                r#"
local cur = redis.call('GET', KEYS[1])
if ARGV[1] == '0' then
  if cur ~= false then return redis.error_reply('fsm state changed concurrently') end
else
  if cur == false then return redis.error_reply('fsm state changed concurrently') end
  if cur ~= ARGV[2] then
    return redis.error_reply('fsm state changed concurrently')
  end
end
redis.call('SET', KEYS[1], ARGV[3])
return 1
"#,
            );
            let _: i64 = script
                .key(&redis_key)
                .arg(if expected.is_some() { "1" } else { "0" })
                .arg(expected_json)
                .arg(value_json)
                .invoke_async(&mut conn)
                .await
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    fn cas_clear_json(
        &self,
        key: Key,
        name: &'static str,
        expected: Option<serde_json::Value>,
    ) -> BoxFuture<'_, Result<(), String>> {
        let client = self.client.clone();
        let redis_key = self.redis_key(key, name);
        Box::pin(async move {
            let mut conn = client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| e.to_string())?;
            let expected_json = match &expected {
                Some(v) => serde_json::to_string(v).map_err(|e| e.to_string())?,
                None => String::new(),
            };
            let script = redis::Script::new(
                r#"
local cur = redis.call('GET', KEYS[1])
if ARGV[1] == '0' then
  if cur ~= false then return redis.error_reply('fsm state changed concurrently') end
else
  if cur == false then return redis.error_reply('fsm state changed concurrently') end
  if cur ~= ARGV[2] then
    return redis.error_reply('fsm state changed concurrently')
  end
end
redis.call('DEL', KEYS[1])
return 1
"#,
            );
            let _: i64 = script
                .key(&redis_key)
                .arg(if expected.is_some() { "1" } else { "0" })
                .arg(expected_json)
                .invoke_async(&mut conn)
                .await
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }
}

type KeyLock = Arc<tokio::sync::Mutex<()>>;

/// What the plugin stores in the bot's extensions.
struct Config {
    storage: Arc<dyn FsmStorage>,
    scope: Scope,
    namespace: Option<String>,
    locks: Mutex<HashMap<(Key, TypeId), KeyLock>>,
    names: Mutex<HashMap<&'static str, &'static str>>,
}

impl Config {
    fn lock_for(&self, key: Key, state: TypeId) -> KeyLock {
        let mut locks = self.locks.lock().unwrap_or_else(|e| e.into_inner());
        locks.retain(|_, v| Arc::strong_count(v) > 1);
        locks
            .entry((key, state))
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    fn state_name<S: Fsm>(&self) -> &'static str {
        let base = S::state_name();
        match &self.namespace {
            Some(ns) if !ns.is_empty() => {
                let mut names = self.names.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(name) = names.get(base) {
                    return name;
                }
                let leaked = leak_name(format!("{ns}:{base}"));
                names.insert(base, leaked);
                leaked
            }
            _ => base,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            storage: Arc::new(MemoryStorage::default()),
            scope: Scope::default(),
            namespace: None,
            locks: Mutex::new(HashMap::new()),
            names: Mutex::new(HashMap::new()),
        }
    }
}

fn leak_name(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

/// Configures the state machines. Optional: without it states live in memory and
/// belong to a user.
pub struct FsmPlugin {
    storage: Arc<dyn FsmStorage>,
    scope: Scope,
    namespace: Option<String>,
}

impl FsmPlugin {
    pub fn new() -> Self {
        Self {
            storage: Arc::new(MemoryStorage::default()),
            scope: Scope::default(),
            namespace: None,
        }
    }

    pub fn memory(self) -> Self {
        self.storage(MemoryStorage::default())
    }

    #[cfg(feature = "sqlite-storage")]
    pub fn sqlite(self, path: impl Into<PathBuf>) -> Self {
        self.storage(SqliteStorage::new(path))
    }

    #[cfg(feature = "redis-storage")]
    pub fn redis(self, client: redis::Client) -> Self {
        self.storage(RedisStorage::new(client))
    }

    #[cfg(feature = "redis-storage")]
    pub fn redis_url(self, url: impl AsRef<str>) -> Result<Self, redis::RedisError> {
        Ok(self.storage(RedisStorage::from_url(url)?))
    }

    pub fn storage(mut self, storage: impl FsmStorage) -> Self {
        self.storage = Arc::new(storage);
        self
    }

    pub fn scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }

    /// Namespaces persisted state names (useful when multiple bots share one storage).
    pub fn namespace(mut self, namespace: impl Into<String>) -> Self {
        let ns = namespace.into();
        self.namespace = (!ns.is_empty()).then_some(ns);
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
            namespace: self.namespace.clone(),
            locks: Mutex::new(HashMap::new()),
            names: Mutex::new(HashMap::new()),
        });
    }

    fn id(&self) -> Option<&'static str> {
        Some("fsm")
    }
}

struct FlowSnapshot {
    json: Option<Option<serde_json::Value>>,
    any: Option<Option<Arc<dyn Any + Send + Sync>>>,
}

/// The current state of the conversation, and the way to change it.
/// Ask for it in a handler: `flow: Flow<Registration>`.
pub struct Flow<S: Fsm> {
    storage: Arc<dyn FsmStorage>,
    key: Key,
    name: &'static str,
    lock: KeyLock,
    current: Option<Arc<S>>,
    observed: Mutex<FlowSnapshot>,
    load_error: Option<String>,
}

impl<S: Fsm> Flow<S> {
    /// The state as it was when the update arrived; `None` if there is none yet.
    pub fn state(&self) -> Option<&S> {
        self.current.as_deref()
    }

    /// Returns storage load error, if reading state failed.
    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    /// Returns state or load error.
    pub fn try_state(&self) -> Result<Option<&S>, &str> {
        if let Some(err) = &self.load_error {
            return Err(err.as_str());
        }
        Ok(self.current.as_deref())
    }

    /// An owned copy of [`state`](Self::state).
    pub fn snapshot(&self) -> Option<S> {
        self.current.as_ref().map(|state| state.duplicate())
    }

    /// Persists a new state. Errors are logged.
    pub async fn set(&self, state: S) {
        if let Err(err) = self.try_set(state).await {
            tracing::warn!(error = %err, state = self.name, "failed to persist fsm state");
        }
    }

    /// Persists a new state and returns storage errors.
    pub async fn try_set(&self, state: S) -> Result<(), String> {
        let _guard = self.lock.lock().await;
        if self.storage.uses_json() {
            let expected = self
                .observed
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .json
                .clone()
                .unwrap_or(None);
            let value = state
                .to_json()
                .ok_or_else(|| "fsm state serialization returned None".to_string())?;
            self.storage
                .cas_set_json(self.key, self.name, expected, value.clone())
                .await?;
            self.observed.lock().unwrap_or_else(|e| e.into_inner()).json = Some(Some(value));
            Ok(())
        } else {
            let expected = self
                .observed
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .any
                .clone()
                .unwrap_or(None);
            let actual = self.storage.get(self.key, TypeId::of::<S>()).await?;
            let same = match (&expected, &actual) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            };
            if !same {
                return Err("fsm state changed concurrently".to_string());
            }
            let value: Arc<dyn Any + Send + Sync> = Arc::new(state);
            self.storage
                .set(self.key, TypeId::of::<S>(), value.clone())
                .await?;
            self.observed.lock().unwrap_or_else(|e| e.into_inner()).any = Some(Some(value));
            Ok(())
        }
    }

    /// Leaves the state machine. Errors are logged.
    pub async fn clear(&self) {
        if let Err(err) = self.try_clear().await {
            tracing::warn!(error = %err, state = self.name, "failed to clear fsm state");
        }
    }

    /// Leaves the state machine and returns storage errors.
    pub async fn try_clear(&self) -> Result<(), String> {
        let _guard = self.lock.lock().await;
        if self.storage.uses_json() {
            let expected = self
                .observed
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .json
                .clone()
                .unwrap_or(None);
            self.storage
                .cas_clear_json(self.key, self.name, expected)
                .await?;
            self.observed.lock().unwrap_or_else(|e| e.into_inner()).json = Some(None);
            Ok(())
        } else {
            let expected = self
                .observed
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .any
                .clone()
                .unwrap_or(None);
            let actual = self.storage.get(self.key, TypeId::of::<S>()).await?;
            let same = match (&expected, &actual) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            };
            if !same {
                return Err("fsm state changed concurrently".to_string());
            }
            self.storage.clear(self.key, TypeId::of::<S>()).await?;
            self.observed.lock().unwrap_or_else(|e| e.into_inner()).any = Some(None);
            Ok(())
        }
    }
}

impl<S: Fsm> FromContext for Flow<S> {
    fn from_context(ctx: &Context) -> BoxFuture<'_, Option<Self>> {
        Box::pin(async move {
            let config = ctx.extensions().get_or_insert_with(Config::default);
            let key = config.scope.key(ctx.update())?;
            let name = config.state_name::<S>();
            let lock = config.lock_for(key, TypeId::of::<S>());
            let (current, observed_json, observed_any, load_error) = {
                let _guard = lock.lock().await;
                if config.storage.uses_json() {
                    match config.storage.get_json(key, name).await {
                        Ok(Some(value)) => {
                            let parsed = S::from_json(value.clone()).map(Arc::new);
                            if parsed.is_none() {
                                (
                                    None,
                                    Some(Some(value)),
                                    None,
                                    Some("fsm state decode failed".to_string()),
                                )
                            } else {
                                (parsed, Some(Some(value)), None, None)
                            }
                        }
                        Ok(None) => (None, Some(None), None, None),
                        Err(err) => {
                            tracing::warn!(error = %err, state = name, "failed to load fsm state");
                            (None, None, None, Some(err))
                        }
                    }
                } else {
                    match config.storage.get(key, TypeId::of::<S>()).await {
                        Ok(Some(state)) => {
                            let parsed = state.clone().downcast::<S>().ok();
                            if parsed.is_none() {
                                (
                                    None,
                                    None,
                                    Some(Some(state)),
                                    Some("fsm state type mismatch".to_string()),
                                )
                            } else {
                                (parsed, None, Some(Some(state)), None)
                            }
                        }
                        Ok(None) => (None, None, Some(None), None),
                        Err(err) => {
                            tracing::warn!(error = %err, state = name, "failed to load fsm state");
                            (None, None, None, Some(err))
                        }
                    }
                }
            };
            Some(Flow {
                storage: config.storage.clone(),
                key,
                name,
                lock,
                current,
                observed: Mutex::new(FlowSnapshot {
                    json: observed_json,
                    any: observed_any,
                }),
                load_error,
            })
        })
    }
}
