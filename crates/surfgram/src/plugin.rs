//! Plugins: units of functionality that can be added to a bot.
//!
//! Ported from the `surfgram` plugin kit: a plugin implements [`Plugin`] to
//! register services in the bot's [`Extensions`]; handler arguments implement
//! [`FromContext`]. Attribute macros made with `surfgram-macro-kit` register
//! handlers as [`Handler`]s (a *matcher* that checks whether the handler
//! applies and returns the future to run).

use crate::runtime::BoxFuture;
use crate::{Bot, Context, HandlerFuture, Update};
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};

/// A registry of services keyed by type. Plugins keep their state here.
#[derive(Default)]
pub struct Extensions {
    map: RwLock<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl Extensions {
    /// Stores `value`, replacing a previous value of the same type.
    pub fn insert<T: Send + Sync + 'static>(&self, value: T) {
        let value: Arc<dyn Any + Send + Sync> = Arc::new(value);
        self.map
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(TypeId::of::<T>(), value);
    }

    pub fn get<T: Send + Sync + 'static>(&self) -> Option<Arc<T>> {
        let value = self
            .map
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&TypeId::of::<T>())
            .cloned()?;
        value.downcast::<T>().ok()
    }

    /// Returns the stored value, creating it with `init` first if there is none.
    /// This is how a plugin provides a default when nobody configured it.
    pub fn get_or_insert_with<T: Send + Sync + 'static>(&self, init: impl FnOnce() -> T) -> Arc<T> {
        if let Some(value) = self.get::<T>() {
            return value;
        }
        let mut map = self.map.write().unwrap_or_else(|e| e.into_inner());
        let entry = map.entry(TypeId::of::<T>()).or_insert_with(|| {
            let value: Arc<dyn Any + Send + Sync> = Arc::new(init());
            value
        });
        entry
            .clone()
            .downcast::<T>()
            .expect("an extension was stored under the wrong type")
    }
}

/// Builds a handler argument from the context. Implement it to let handlers
/// ask for your type: `async fn start(message: Message, flow: Flow<State>)`.
///
/// Returning `None` means "this handler does not apply to this update".
pub trait FromContext: Sized + Send + 'static {
    fn from_context(ctx: &Context) -> BoxFuture<'_, Option<Self>>;
}

impl FromContext for Bot {
    fn from_context(ctx: &Context) -> BoxFuture<'_, Option<Self>> {
        Box::pin(async move { Some(ctx.bot().clone()) })
    }
}

impl FromContext for Update {
    fn from_context(ctx: &Context) -> BoxFuture<'_, Option<Self>> {
        Box::pin(async move { Some(ctx.update().clone()) })
    }
}

/// A plugin. All it has to do is register what it provides; most plugins are
/// just extractors ([`FromContext`]) and need nothing beyond `install`.
///
/// ```ignore
/// Bot::new("TOKEN").plugin(MyPlugin::new()).start_polling().await;
/// ```
pub trait Plugin: Send + Sync + 'static {
    /// Called once when the plugin is added to a bot: put services into
    /// `bot.extensions()`.
    fn install(&self, bot: &Bot);

    /// Called for every update before any handler runs (middleware).
    fn before_update<'a>(&'a self, ctx: &'a Context) -> BoxFuture<'a, ()> {
        let _ = ctx;
        Box::pin(async {})
    }
}

#[derive(Default)]
struct Installed(Mutex<Vec<Arc<dyn Plugin>>>);

impl Bot {
    /// Adds a plugin.
    pub fn plugin(self, plugin: impl Plugin) -> Self {
        plugin.install(&self);
        self.extensions()
            .get_or_insert_with(Installed::default)
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Arc::new(plugin));
        self
    }

    /// The services registered by plugins.
    pub fn extensions(&self) -> &Extensions {
        &self.extensions
    }
}

pub(crate) fn installed(extensions: &Extensions) -> Vec<Arc<dyn Plugin>> {
    extensions
        .get::<Installed>()
        .map(|installed| {
            installed
                .0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        })
        .unwrap_or_default()
}

/// A handler registered by an attribute macro made with `surfgram-macro-kit`.
pub struct Handler {
    /// Name of the handler function.
    pub name: &'static str,
    /// Kind of update it handles (`message`, `callback_query`, ...).
    pub trigger: &'static str,
    /// 0: no conditions, 1: guarded by a plugin (for example a state), 2: has a pattern.
    /// When handlers match, only those of the highest priority run.
    pub priority: u8,
    /// Decides whether the handler applies to the update and, if so, prepares its
    /// arguments and returns the future that runs it.
    pub matcher: fn(Arc<Context>) -> BoxFuture<'static, Option<HandlerFuture>>,
}

inventory::collect!(Handler);

pub(crate) fn handlers() -> Vec<&'static Handler> {
    inventory::iter::<Handler>.into_iter().collect()
}

/// `"/cmd"` matches a command (`/cmd`, `/cmd args`, `/cmd@bot`), `"prefix*"`
/// a prefix, anything else the whole text.
pub fn matches_pattern(text: Option<&str>, pattern: &str) -> bool {
    let Some(text) = text else { return false };
    if let Some(prefix) = pattern.strip_suffix('*') {
        return text.starts_with(prefix);
    }
    if pattern.starts_with('/') {
        let first = text.split_whitespace().next().unwrap_or("");
        let command = first.split('@').next().unwrap_or(first);
        return command == pattern;
    }
    text == pattern
}
