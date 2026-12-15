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

/// What a plugin's update hook decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginFlow {
    /// Run the remaining plugins and handlers.
    Continue,
    /// Stop processing this update.
    Block,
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

    /// Called for every update before any handler runs.
    ///
    /// The plugin may add values for this update only with `ctx.injected` and
    /// stop the update by returning [`PluginFlow::Block`].
    fn before_update<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, PluginFlow> {
        let _ = ctx;
        Box::pin(async { PluginFlow::Continue })
    }

    /// Stable identity, used to replace a plugin when it is installed again.
    ///
    /// Compile-time plugins rely on this: a user-provided configuration with the
    /// same id wins over the default one installed when the crate was linked.
    fn id(&self) -> Option<&'static str> {
        None
    }

    /// Execution/install order (lower runs first). Plugins with the same order
    /// keep insertion order.
    fn order(&self) -> i32 {
        0
    }
}

/// A plugin that installs itself as soon as its crate is linked into the binary.
///
/// Plugin crates register one with [`inventory::submit!`]. This is what makes a
/// plugin a *compile-time* plugin: depending on the crate is enough, no
/// `Bot::plugin` call is required.
pub struct CompileTimePlugin {
    /// Short name used in diagnostics.
    pub name: &'static str,
    /// Installation order (lower runs first). Default is 0.
    pub order: i32,
    /// Called once for every new [`Bot`].
    pub install: fn(&Bot),
}

impl CompileTimePlugin {
    /// Creates a registration. Intended for `inventory::submit!`.
    pub const fn new(name: &'static str, install: fn(&Bot)) -> Self {
        Self {
            name,
            order: 0,
            install,
        }
    }

    /// Sets installation order (lower runs first).
    pub const fn with_order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }
}

inventory::collect!(CompileTimePlugin);

/// Installs every plugin whose crate was linked.
pub(crate) fn install_compile_time(bot: &Bot) {
    let mut plugins: Vec<&CompileTimePlugin> =
        inventory::iter::<CompileTimePlugin>.into_iter().collect();
    plugins.sort_by_key(|p| (p.order, p.name));
    for plugin in plugins {
        (plugin.install)(bot);
    }
}

#[derive(Default)]
struct Installed(Mutex<Vec<Arc<dyn Plugin>>>);

impl Bot {
    /// Adds a plugin.
    ///
    /// Installing a plugin whose [`Plugin::id`] matches an installed one replaces
    /// it, so an explicitly configured plugin overrides a compile-time default.
    pub fn plugin(self, plugin: impl Plugin) -> Self {
        plugin.install(&self);
        let installed = self.extensions().get_or_insert_with(Installed::default);
        let mut plugins = installed.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(id) = plugin.id() {
            plugins.retain(|existing| existing.id() != Some(id));
        }
        plugins.push(Arc::new(plugin));
        plugins.sort_by_key(|p| p.order());
        drop(plugins);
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
    matches_pattern_with_bot(text, pattern, None)
}

pub fn matches_pattern_with_bot(
    text: Option<&str>,
    pattern: &str,
    bot_username: Option<&str>,
) -> bool {
    let Some(text) = text else { return false };
    if let Some(prefix) = pattern.strip_suffix('*') {
        if !text.starts_with(prefix) {
            return false;
        }
        if prefix.starts_with('/') {
            let first = text.split_whitespace().next().unwrap_or("");
            let mut parts = first.splitn(2, '@');
            let _command = parts.next().unwrap_or(first);
            if let Some(target) = parts.next() {
                if !target.is_empty() {
                    match bot_username {
                        Some(name) => return target.eq_ignore_ascii_case(name),
                        None => return true,
                    }
                }
            }
        }
        return true;
    }
    if pattern.starts_with('/') {
        let first = text.split_whitespace().next().unwrap_or("");
        let mut parts = first.splitn(2, '@');
        let command = parts.next().unwrap_or(first);
        if command != pattern {
            return false;
        }
        match parts.next() {
            Some(target) if !target.is_empty() => match bot_username {
                Some(name) => target.eq_ignore_ascii_case(name),
                None => true,
            },
            _ => true,
        }
    } else {
        text == pattern
    }
}
