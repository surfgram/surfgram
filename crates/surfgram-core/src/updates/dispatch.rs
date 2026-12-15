use crate::path::{match_template, Captures, PathCache};
use crate::plugin::PluginFlow;
use crate::runtime::{Context, RuntimeConfig};
use crate::{Bot, Update};
use futures_util::FutureExt;
use std::any::Any;
use std::collections::HashMap;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinSet;
use tracing::Instrument;

pub type HandlerFuture = Pin<Box<dyn Future<Output = ()> + Send>>;

type MatchedHandler = (&'static str, HandlerFuture);
type BestHandlers = HashMap<&'static str, (u32, Vec<MatchedHandler>)>;

pub struct Handler {
    pub name: &'static str,
    pub trigger: &'static str,
    pub pattern: Option<&'static str>,
    pub predicate: Option<fn(&Update) -> bool>,
    pub priority: u32,
    pub dispatch: fn(&Update, &Bot, &Captures, &Context) -> Option<HandlerFuture>,
}

inventory::collect!(Handler);

static HANDLERS: std::sync::OnceLock<Vec<&'static Handler>> = std::sync::OnceLock::new();

fn handlers() -> &'static [&'static Handler] {
    HANDLERS.get_or_init(|| {
        let mut v: Vec<&'static Handler> = inventory::iter::<Handler>.into_iter().collect();
        v.sort_by_key(|h| std::cmp::Reverse(h.priority));
        v
    })
}

/// Tracks spawned handler tasks so shutdown can wait for (or abort) them.
#[derive(Clone, Default)]
pub struct TaskTracker {
    inner: Arc<TrackerInner>,
}

struct TrackerInner {
    tasks: Mutex<JoinSet<()>>,
    notify: Notify,
}

impl Default for TrackerInner {
    fn default() -> Self {
        Self {
            tasks: Mutex::new(JoinSet::new()),
            notify: Notify::new(),
        }
    }
}

impl TaskTracker {
    pub fn new() -> Self {
        Self::default()
    }

    fn spawn<F>(&self, future: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let inner = self.inner.clone();
        let mut tasks = lock(&self.inner.tasks);
        tasks.spawn(async move {
            let _guard = CompletionGuard { inner };
            if let Err(payload) = AssertUnwindSafe(future).catch_unwind().await {
                tracing::error!(
                    panic = %panic_message(payload.as_ref()),
                    "surfgram handler panicked"
                );
            }
        });
    }

    /// Waits until every tracked task has finished.
    pub async fn wait(&self) {
        loop {
            let notified = self.inner.notify.notified();
            let done = {
                let mut tasks = lock(&self.inner.tasks);
                while let Some(result) = tasks.try_join_next() {
                    if let Err(error) = result {
                        if error.is_panic() {
                            tracing::error!("surfgram task panicked");
                        } else {
                            tracing::debug!("surfgram task was cancelled");
                        }
                    }
                }
                tasks.is_empty()
            };
            if done {
                return;
            }
            notified.await;
        }
    }

    /// Waits for tasks and aborts the remaining ones after `timeout`.
    ///
    /// Returns `true` when the tracker drained cleanly, `false` when some
    /// tasks had to be aborted.
    pub async fn shutdown(&self, timeout: Duration) -> bool {
        match tokio::time::timeout(timeout, self.wait()).await {
            Ok(()) => true,
            Err(_) => {
                {
                    let mut tasks = lock(&self.inner.tasks);
                    tasks.abort_all();
                }
                let _ = tokio::time::timeout(Duration::from_secs(1), self.wait()).await;
                false
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        lock(&self.inner.tasks).is_empty()
    }
}

struct CompletionGuard {
    inner: Arc<TrackerInner>,
}

impl Drop for CompletionGuard {
    fn drop(&mut self) {
        self.inner.notify.notify_waiters();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<&str>() {
        message
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.as_str()
    } else {
        "non-string panic payload"
    }
}

#[derive(Default)]
struct UpdateTrackerInner {
    pending: Mutex<usize>,
    notify: Notify,
}

#[derive(Clone, Default)]
struct UpdateTracker {
    inner: Arc<UpdateTrackerInner>,
}

impl UpdateTracker {
    fn start(&self) {
        *lock(&self.inner.pending) += 1;
    }

    fn finish(&self) {
        let mut pending = lock(&self.inner.pending);
        *pending = pending.saturating_sub(1);
        if *pending == 0 {
            self.inner.notify.notify_waiters();
        }
    }

    async fn wait(&self) {
        loop {
            let notified = self.inner.notify.notified();
            if *lock(&self.inner.pending) == 0 {
                return;
            }
            notified.await;
        }
    }
}

struct UpdateTaskGuard {
    tracker: UpdateTracker,
}

impl Drop for UpdateTaskGuard {
    fn drop(&mut self) {
        self.tracker.finish();
    }
}

/// Runs plugin update hooks, resolves handlers and spawns their futures with bounded concurrency.
pub struct Dispatcher {
    update_slots: Option<Arc<Semaphore>>,
    handler_slots: Option<Arc<Semaphore>>,
    tasks: TaskTracker,
    pub(crate) shutdown_timeout: Duration,
}

impl Dispatcher {
    pub fn new(config: &RuntimeConfig) -> Arc<Self> {
        Arc::new(Self {
            update_slots: config
                .max_concurrent_updates
                .map(|n| Arc::new(Semaphore::new(n.max(1)))),
            handler_slots: config
                .max_concurrent_handlers
                .map(|n| Arc::new(Semaphore::new(n.max(1)))),
            tasks: TaskTracker::new(),
            shutdown_timeout: config.shutdown_timeout,
        })
    }

    /// Acquires an update slot, applying backpressure when the limit is reached.
    pub async fn spawn_update(self: &Arc<Self>, update: Update, bot: Bot) -> DispatchHandle {
        let permit = match self.acquire_update().await {
            Some(permit) => permit,
            None => {
                let tracker = UpdateTracker::default();
                return DispatchHandle {
                    tracker,
                    timeout: self.shutdown_timeout,
                };
            }
        };
        self.spawn_with_permit(update, bot, permit)
    }

    /// Tries to reserve an update slot. Returns `false` when the dispatcher is full.
    ///
    /// Webhooks use this to answer `503` so Telegram retries the update later
    /// instead of buffering an unbounded number of tasks in memory.
    pub fn try_spawn_update(self: &Arc<Self>, update: Update, bot: Bot) -> bool {
        let permit = match &self.update_slots {
            Some(slots) => match slots.clone().try_acquire_owned() {
                Ok(permit) => Some(permit),
                Err(_) => return false,
            },
            None => None,
        };
        let _ = self.spawn_with_permit(update, bot, permit);
        true
    }

    async fn acquire_update(&self) -> Option<Option<OwnedSemaphorePermit>> {
        match &self.update_slots {
            Some(slots) => slots.clone().acquire_owned().await.ok().map(Some),
            None => Some(None),
        }
    }

    fn spawn_with_permit(
        self: &Arc<Self>,
        update: Update,
        bot: Bot,
        permit: Option<OwnedSemaphorePermit>,
    ) -> DispatchHandle {
        let dispatcher = self.clone();
        let update_id = update.update_id;
        let span = tracing::info_span!("update", update_id);
        let tracker = UpdateTracker::default();
        let task_tracker = tracker.clone();
        task_tracker.start();
        let process_tracker = tracker.clone();
        self.tasks.spawn(
            async move {
                let _guard = UpdateTaskGuard {
                    tracker: task_tracker,
                };
                let _permit = permit;
                let transport = bot.api.transport.clone();
                crate::runtime::scope_transport(
                    transport,
                    dispatcher.process_update(update, bot, process_tracker),
                )
                .await;
            }
            .instrument(span),
        );
        DispatchHandle {
            tracker,
            timeout: self.shutdown_timeout,
        }
    }

    async fn process_update(
        self: &Arc<Self>,
        update: Update,
        bot: Bot,
        update_tracker: UpdateTracker,
    ) {
        let Ok(value) = serde_json::to_value(&update) else {
            return;
        };
        let cache = PathCache::build(&value);

        let mut ctx = Context::for_dispatch(update.clone(), bot.clone(), bot.state.clone());

        // Plugins run before any handler. A plugin may extend the context for
        // this update (injected values) or stop it.
        for plugin in crate::plugin::installed(ctx.extensions()) {
            if plugin.before_update(&mut ctx).await == PluginFlow::Block {
                return;
            }
        }

        let ctx = Arc::new(ctx);

        dispatch_plugin_handlers(self, ctx.clone(), update_tracker.clone()).await;

        let mut best: BestHandlers = HashMap::new();

        let bot_username = bot.config.bot_username.as_deref();
        for handler in handlers() {
            let Some(captures) = resolve_captures(&cache, handler, bot_username) else {
                continue;
            };

            if let Some(pred) = handler.predicate {
                if !pred(&update) {
                    continue;
                }
            }

            if let Some(future) = (handler.dispatch)(&update, &bot, &captures, &ctx) {
                let entry = best
                    .entry(handler.trigger)
                    .or_insert((handler.priority, Vec::new()));

                if handler.priority > entry.0 {
                    entry.0 = handler.priority;
                    entry.1.clear();
                    entry.1.push((handler.name, future));
                } else if handler.priority == entry.0 {
                    entry.1.push((handler.name, future));
                }
            }
        }

        let handler_slots = self.handler_slots.clone();
        for (_, (_, futures)) in best {
            for (name, future) in futures {
                let permit = match &handler_slots {
                    Some(slots) => match slots.clone().acquire_owned().await {
                        Ok(permit) => Some(permit),
                        Err(_) => continue,
                    },
                    None => None,
                };
                let span = tracing::info_span!("handler", name);
                let transport = bot.api.transport.clone();
                let task_tracker = update_tracker.clone();
                task_tracker.start();
                self.tasks.spawn(
                    async move {
                        let _guard = UpdateTaskGuard {
                            tracker: task_tracker,
                        };
                        let _permit = permit;
                        crate::runtime::scope_transport(transport, future).await;
                    }
                    .instrument(span),
                );
            }
        }
    }

    /// Waits for all in-flight updates and handlers.
    pub async fn shutdown(&self) -> bool {
        self.tasks.shutdown(self.shutdown_timeout).await
    }

    pub async fn wait(&self) {
        self.tasks.wait().await;
    }
}

/// Handle returned by [`Bot::handle_update`].
pub struct DispatchHandle {
    tracker: UpdateTracker,
    timeout: Duration,
}

impl DispatchHandle {
    /// Waits for the update and every handler it spawned.
    pub async fn join(self) -> bool {
        let timeout = self.timeout;
        self.join_with_timeout(timeout).await
    }

    /// Waits with a custom timeout instead of the bot's configured shutdown timeout.
    pub async fn join_with_timeout(self, timeout: Duration) -> bool {
        tokio::time::timeout(timeout, self.tracker.wait())
            .await
            .is_ok()
    }
}

/// Runs matcher-registered plugin handlers; only those of the highest priority run.
async fn dispatch_plugin_handlers(
    dispatcher: &Arc<Dispatcher>,
    ctx: Arc<Context>,
    update_tracker: UpdateTracker,
) {
    let mut matched: Vec<(u8, &'static str, HandlerFuture)> = Vec::new();
    for handler in crate::plugin::handlers() {
        if let Some(future) = (handler.matcher)(ctx.clone()).await {
            matched.push((handler.priority, handler.name, future));
        }
    }

    let Some(top) = matched.iter().map(|(priority, _, _)| *priority).max() else {
        return;
    };

    let handler_slots = dispatcher.handler_slots.clone();
    for (priority, name, future) in matched {
        if priority != top {
            continue;
        }
        let permit = match &handler_slots {
            Some(slots) => match slots.clone().acquire_owned().await {
                Ok(permit) => Some(permit),
                Err(_) => continue,
            },
            None => None,
        };
        let span = tracing::info_span!("handler", name);
        let transport = ctx.bot().api.transport.clone();
        let task_tracker = update_tracker.clone();
        task_tracker.start();
        dispatcher.tasks.spawn(
            async move {
                let _guard = UpdateTaskGuard {
                    tracker: task_tracker,
                };
                let _permit = permit;
                crate::runtime::scope_transport(transport, future).await;
            }
            .instrument(span),
        );
    }
}

fn resolve_captures(
    cache: &PathCache,
    handler: &Handler,
    bot_username: Option<&str>,
) -> Option<Captures> {
    match handler.pattern {
        Some(pattern) if pattern.contains('{') => {
            let text = cache.get_exact(handler.trigger)?.as_str()?;
            let values = match_template(text, pattern, bot_username)?;
            Some(Captures { values })
        }
        Some(pattern) => {
            let text = cache.get_exact(handler.trigger)?.as_str()?;
            if !crate::plugin::matches_pattern_with_bot(Some(text), pattern, bot_username) {
                return None;
            }
            Some(Captures::empty())
        }
        None => {
            let value = cache.get_exact(handler.trigger)?;
            if value.is_null() {
                return None;
            }
            Some(Captures::empty())
        }
    }
}
