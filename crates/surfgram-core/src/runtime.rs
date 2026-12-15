use crate::errors::ApiError;
use crate::media::upload::{collecting, Attachment};
use crate::methods::ApiMethod;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, RwLock};
use std::time::Duration;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Runtime tuning shared by polling, webhooks and manual dispatch.
#[derive(Clone, Debug)]
pub struct RuntimeConfig {
    /// Maximum number of updates processed concurrently. `None` means unbounded.
    pub max_concurrent_updates: Option<usize>,
    /// Maximum number of handler futures running concurrently. `None` means unbounded.
    pub max_concurrent_handlers: Option<usize>,
    /// How long graceful shutdown waits for in-flight handlers before aborting them.
    pub shutdown_timeout: Duration,
    /// Bot username (without @) used for command matching in groups.
    pub bot_username: Option<String>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            max_concurrent_updates: Some(64),
            max_concurrent_handlers: Some(256),
            shutdown_timeout: Duration::from_secs(10),
            bot_username: None,
        }
    }
}

pub trait Transport: Send + Sync {
    fn send(
        &self,
        method: &'static str,
        params: serde_json::Value,
    ) -> BoxFuture<'_, Result<serde_json::Value, Error>>;

    fn send_multipart(
        &self,
        method: &'static str,
        params: serde_json::Value,
        files: Vec<Attachment>,
    ) -> BoxFuture<'_, Result<serde_json::Value, Error>> {
        let _ = (method, params, files);
        Box::pin(async {
            Err(Error::Transport(
                "this transport does not support file uploads".into(),
            ))
        })
    }

    fn download(&self, file_path: String) -> BoxFuture<'_, Result<Vec<u8>, Error>> {
        let _ = file_path;
        Box::pin(async {
            Err(Error::Transport(
                "this transport does not support file downloads".into(),
            ))
        })
    }

    fn as_any(&self) -> &dyn Any {
        &()
    }
}

#[derive(Debug)]
pub enum Error {
    NoTransport,
    /// A non-retryable, local transport/configuration error.
    Transport(String),
    /// A retryable network error (connection reset, DNS, timeout, ...).
    Network(String),
    /// A non-2xx HTTP response whose body could not be decoded as a Bot API error.
    Http {
        status: u16,
        body: String,
        retry_after: Option<Duration>,
    },
    Api(ApiError),
    Serialize(serde_json::Error),
    Decode(serde_json::Error),
}

impl Error {
    /// Whether retrying the same request may succeed.
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Network(_) => true,
            Error::Http { status, .. } => *status == 429 || (500..600).contains(status),
            Error::Api(error) => {
                error.retry_after().is_some()
                    || error.code() == 429
                    || (500..600).contains(&error.code())
            }
            _ => false,
        }
    }

    /// A server-provided delay before the next attempt, when available.
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Error::Http { retry_after, .. } => *retry_after,
            Error::Api(error) => error
                .retry_after()
                .filter(|seconds| *seconds > 0)
                .map(|seconds| Duration::from_secs(seconds as u64)),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoTransport => f.write_str("no transport: create a bot first"),
            Error::Transport(message) => write!(f, "transport error: {message}"),
            Error::Network(message) => write!(f, "network error: {message}"),
            Error::Http { status, body, .. } => {
                write!(f, "unexpected HTTP {status} response: {body}")
            }
            Error::Api(err) => fmt::Display::fmt(err, f),
            Error::Serialize(error) => write!(f, "failed to serialize the request: {error}"),
            Error::Decode(error) => write!(f, "failed to decode the response: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Serialize(error) | Error::Decode(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone, Default)]
pub struct State {
    inner: Arc<RwLock<HashMap<TypeId, Box<dyn Any + Send + Sync>>>>,
}

impl State {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert<T: Send + Sync + 'static>(&self, value: T) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(TypeId::of::<T>(), Box::new(value));
    }

    pub fn get<T: Clone + Send + Sync + 'static>(&self) -> Option<T> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&TypeId::of::<T>())?
            .downcast_ref::<T>()
            .cloned()
    }
}

pub struct Context {
    pub state: State,
    /// Values injected for this update only (plugin update hooks, ...),
    /// keyed by type. Checked before [`State`] when resolving handler arguments.
    pub injected: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
    /// The update currently being handled.
    pub update: crate::Update,
    /// The bot handling the update.
    pub bot: Option<crate::Bot>,
}

impl Context {
    pub fn new(state: State) -> Self {
        Self {
            state,
            injected: HashMap::new(),
            update: crate::Update::default(),
            bot: None,
        }
    }

    /// Context for one update dispatched by `bot`.
    pub fn for_dispatch(update: crate::Update, bot: crate::Bot, state: State) -> Self {
        Self {
            state,
            injected: HashMap::new(),
            update,
            bot: Some(bot),
        }
    }

    /// The update currently being handled.
    pub fn update(&self) -> &crate::Update {
        &self.update
    }

    /// The bot handling the update.
    pub fn bot(&self) -> &crate::Bot {
        self.bot
            .as_ref()
            .expect("this Context has no bot (created with Context::new?)")
    }

    /// Services registered by plugins on the bot.
    pub fn extensions(&self) -> &crate::plugin::Extensions {
        self.bot().extensions()
    }
}

pub trait FromState: Sized {
    fn from_state(ctx: &Context) -> Option<Self>;
}

impl<T: Clone + Send + Sync + 'static> FromState for T {
    fn from_state(ctx: &Context) -> Option<Self> {
        if let Some(val) = ctx.injected.get(&TypeId::of::<T>()) {
            if let Some(v) = val.downcast_ref::<T>() {
                return Some(v.clone());
            }
        }
        if let Some(bot) = ctx.bot.as_ref() {
            if let Some(v) = bot.extensions().get::<T>() {
                return Some((*v).clone());
            }
        }
        ctx.state.get::<T>()
    }
}

static DEFAULT: RwLock<Option<Arc<dyn Transport>>> = RwLock::new(None);

tokio::task_local! {
    static CURRENT_TRANSPORT: Arc<dyn Transport>;
}

/// Sets process-wide fallback transport (legacy/global). Prefer per-bot scoped transport.
pub fn set_default_transport(transport: Arc<dyn Transport>) {
    *DEFAULT.write().unwrap_or_else(|e| e.into_inner()) = Some(transport);
}

/// Current transport: task-local (bot/dispatch scope) first, then global fallback.
pub fn default_transport() -> Option<Arc<dyn Transport>> {
    if let Ok(t) = CURRENT_TRANSPORT.try_with(|t| t.clone()) {
        return Some(t);
    }
    DEFAULT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Runs `fut` with `transport` as the task-local default transport.
pub async fn scope_transport<T>(transport: Arc<dyn Transport>, fut: impl Future<Output = T>) -> T {
    CURRENT_TRANSPORT.scope(transport, fut).await
}

pub async fn call<M: ApiMethod>(
    transport: Option<Arc<dyn Transport>>,
    params: M,
) -> Result<M::Response, Error> {
    let transport = transport
        .or_else(default_transport)
        .ok_or(Error::NoTransport)?;
    let (body, files) = collecting(|| serde_json::to_value(&params));
    let body = body.map_err(Error::Serialize)?;
    drop(params);
    let result = if files.is_empty() {
        transport.send(M::METHOD.as_str(), body).await?
    } else {
        transport
            .send_multipart(M::METHOD.as_str(), body, files)
            .await?
    };
    serde_json::from_value(result).map_err(Error::Decode)
}
