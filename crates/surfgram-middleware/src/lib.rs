//! Middleware as a compile-time plugin.
//!
//! Enable the `middleware` feature on the `surfgram` facade (or depend on this
//! crate directly). The plugin installs itself on every new [`Bot`] and
//! collects every [`macro@middleware`] function of the binary:
//!
//! ```ignore
//! use surfgram::Message;
//! use surfgram::middleware::middleware;
//!
//! #[derive(Clone)]
//! struct User(String);
//!
//! #[middleware]
//! async fn authenticate(message: Message) -> Option<User> {
//!     Some(User(message.from?.first_name))
//! }
//!
//! #[surfgram::on_message("/start")]
//! async fn start(message: Message, user: User) {
//!     message.send_message(format!("Hello, {}!", user.0)).await.ok();
//! }
//! ```
//!
//! A middleware runs before the handlers of an update:
//!
//! * `Some(value)` injects `value` into this update, so handlers can take it as
//!   an argument of that type;
//! * `None` blocks the update.
//!
//! Middleware with a higher `order` runs first:
//!
//! ```ignore
//! #[middleware(order = 10)]
//! async fn authenticate(message: Message) -> Option<User> { /* ... */ }
//! ```
//!
//! The macro is re-exported from `surfgram-middleware-derive` so a single
//! `use surfgram_middleware::middleware` is enough.

extern crate self as surfgram_middleware;
extern crate surfgram_core as surfgram;

use std::any::Any;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use surfgram::{Bot, BoxFuture, Context, Plugin, PluginFlow, Update};

/// The result of one middleware.
pub enum MiddlewareResult {
    /// Continue with the next middleware.
    Continue,
    /// Stop processing this update.
    Block,
    /// Make a value available to the handlers of this update.
    Inject(Box<dyn Any + Send + Sync>),
}

pub type MiddlewareFuture<'a> = Pin<Box<dyn Future<Output = MiddlewareResult> + Send + 'a>>;

/// A unit of logic that runs before the handlers of an update.
///
/// Implemented by [`macro@middleware`]; implementing it by hand is possible but
/// rarely needed.
pub trait Middleware: Send + Sync + 'static {
    fn process<'a>(
        &'a self,
        update: &'a Update,
        bot: &'a Bot,
        ctx: &'a Context,
    ) -> MiddlewareFuture<'a>;
}

/// Registration emitted by [`macro@middleware`] and collected with `inventory`.
pub struct MiddlewareRegistration {
    /// Function name, used for ordering and diagnostics.
    pub name: &'static str,
    /// Higher runs first.
    pub order: i32,
    /// Creates the middleware value.
    pub create: fn() -> Arc<dyn Middleware>,
}

inventory::collect!(MiddlewareRegistration);

/// Runs the middlewares registered in the binary.
///
/// The default chain is installed automatically when the crate is linked. Build
/// a configured chain with [`MiddlewarePlugin::new`] and override it:
///
/// ```ignore
/// Bot::new(token).plugin(MiddlewarePlugin::new().with(MyMiddleware));
/// ```
pub struct MiddlewarePlugin {
    middlewares: Vec<Arc<dyn Middleware>>,
}

impl MiddlewarePlugin {
    /// The middleware registered in the binary, highest `order` first.
    pub fn new() -> Self {
        let mut registrations: Vec<&'static MiddlewareRegistration> =
            inventory::iter::<MiddlewareRegistration>().collect();
        registrations.sort_by(|a, b| b.order.cmp(&a.order).then_with(|| a.name.cmp(b.name)));

        Self {
            middlewares: registrations
                .into_iter()
                .map(|registration| (registration.create)())
                .collect(),
        }
    }

    /// Appends a middleware after the registered ones.
    pub fn with(mut self, middleware: impl Middleware) -> Self {
        self.middlewares.push(Arc::new(middleware));
        self
    }

    /// The configured chain.
    pub fn middlewares(&self) -> &[Arc<dyn Middleware>] {
        &self.middlewares
    }
}

impl Default for MiddlewarePlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for MiddlewarePlugin {
    fn install(&self, _bot: &Bot) {}

    fn before_update<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, PluginFlow> {
        Box::pin(async move {
            for middleware in &self.middlewares {
                match middleware.process(ctx.update(), ctx.bot(), ctx).await {
                    MiddlewareResult::Continue => {}
                    MiddlewareResult::Block => return PluginFlow::Block,
                    MiddlewareResult::Inject(value) => {
                        let type_id = (*value).type_id();
                        ctx.injected.insert(type_id, value);
                    }
                }
            }
            PluginFlow::Continue
        })
    }

    fn id(&self) -> Option<&'static str> {
        Some("middleware")
    }
}

fn install_default_middleware(bot: &Bot) {
    let _ = bot.clone().plugin(MiddlewarePlugin::new());
}

inventory::submit! {
    surfgram::CompileTimePlugin::new("middleware", install_default_middleware)
}

pub use surfgram_middleware_derive::middleware;
