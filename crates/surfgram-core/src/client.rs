use crate::runtime::{default_transport, scope_transport, Error, RuntimeConfig, Transport};
use crate::transport::http::{HttpConfig, HttpTransport};
use crate::updates::dispatch::{DispatchHandle, Dispatcher};
use crate::{Api, Bot, Update};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

impl Bot {
    pub fn new(token: impl AsRef<str>) -> Self {
        Self::with_transport(Arc::new(HttpTransport::new(token)))
    }

    /// Creates a bot with an explicit HTTP configuration.
    pub fn with_http_config(token: impl AsRef<str>, config: HttpConfig) -> Result<Self, Error> {
        let transport = HttpTransport::builder(token).config(config).build()?;
        Ok(Self::with_transport(Arc::new(transport)))
    }

    pub fn from_default() -> Option<Self> {
        default_transport().map(Self::with_transport)
    }

    pub fn state<T: Send + Sync + 'static>(self, value: T) -> Self {
        self.state.insert(value);
        self
    }

    /// Limits how many updates are processed concurrently.
    ///
    /// Polling applies backpressure; webhooks answer `503` so Telegram retries.
    pub fn max_concurrent_updates(mut self, limit: usize) -> Self {
        Arc::make_mut(&mut self.config).max_concurrent_updates = Some(limit.max(1));
        self
    }

    /// Removes the concurrent-update limit.
    pub fn unbounded_updates(mut self) -> Self {
        Arc::make_mut(&mut self.config).max_concurrent_updates = None;
        self
    }

    /// Sets bot username (without @) so command matching ignores commands addressed to other bots.
    pub fn username(mut self, username: impl Into<String>) -> Self {
        let username = username.into();
        let username = username.trim().trim_start_matches('@').to_ascii_lowercase();
        Arc::make_mut(&mut self.config).bot_username = (!username.is_empty()).then_some(username);
        self
    }

    /// Limits how many handler futures run concurrently across all updates.
    pub fn max_concurrent_handlers(mut self, limit: usize) -> Self {
        Arc::make_mut(&mut self.config).max_concurrent_handlers = Some(limit.max(1));
        self
    }

    /// Removes the concurrent-handler limit.
    pub fn unbounded_handlers(mut self) -> Self {
        Arc::make_mut(&mut self.config).max_concurrent_handlers = None;
        self
    }

    /// Sets how long graceful shutdown waits for in-flight handlers.
    pub fn shutdown_timeout(mut self, timeout: Duration) -> Self {
        Arc::make_mut(&mut self.config).shutdown_timeout = timeout;
        self
    }

    pub fn runtime_config(&self) -> &RuntimeConfig {
        &self.config
    }

    /// Processes one update with the bot's runtime limits and waits for handlers.
    ///
    /// This is useful for tests and for custom webhook servers.
    /// It uses a fresh dispatcher (so it does not share limits with other manual loops).
    /// For a shared limit across manual updates, use [`Bot::dispatcher`] / [`Bot::dispatch`].
    pub async fn handle_update(&self, update: Update) -> bool {
        let dispatcher = Dispatcher::new(&self.config);
        let _ = dispatcher.clone().spawn_update(update, self.clone()).await;
        dispatcher.shutdown().await
    }

    /// Returns a reusable dispatcher that applies this bot's runtime limits.
    ///
    /// Use this for custom update loops (e.g. your own webhook server) when you
    /// want a shared concurrency limit across updates.
    pub fn dispatcher(&self) -> Arc<Dispatcher> {
        type DispatcherSlot = (
            Arc<Dispatcher>,
            Option<usize>,
            Option<usize>,
            std::time::Duration,
        );
        struct SharedDispatcher(std::sync::Mutex<DispatcherSlot>);
        let cfg = self.runtime_config();
        let key = (
            cfg.max_concurrent_updates,
            cfg.max_concurrent_handlers,
            cfg.shutdown_timeout,
        );
        let shared = self.extensions().get_or_insert_with(|| {
            SharedDispatcher(std::sync::Mutex::new((
                Dispatcher::new(cfg),
                key.0,
                key.1,
                key.2,
            )))
        });
        let mut slot = shared.0.lock().unwrap_or_else(|e| e.into_inner());
        if (slot.1, slot.2, slot.3) != key {
            *slot = (Dispatcher::new(cfg), key.0, key.1, key.2);
        }
        slot.0.clone()
    }

    /// Processes one update without waiting. Await [`DispatchHandle::join`] to drain.
    ///
    /// This uses a reusable per-bot dispatcher so runtime limits apply across calls.
    pub async fn dispatch(&self, update: Update) -> DispatchHandle {
        let dispatcher = self.dispatcher();
        dispatcher.spawn_update(update, self.clone()).await
    }

    pub fn with_proxy(self, proxy_url: impl AsRef<str>) -> Result<Self, Error> {
        let transport = {
            let http = self
                .api
                .transport()
                .as_any()
                .downcast_ref::<HttpTransport>()
                .ok_or_else(|| {
                    Error::Transport(
                        "with_proxy: the bot is not using the built-in HttpTransport".into(),
                    )
                })?;

            HttpTransport::builder(http.token())
                .api_url(http.api_url())
                .config(http.config().clone())
                .proxy(proxy_url.as_ref())
                .build()?
        };

        Ok(Self {
            api: Api::with_transport(Arc::new(transport)),
            state: self.state,
            config: self.config,
            extensions: self.extensions,
        })
    }

    /// The transport used by this bot.
    pub fn transport(&self) -> Arc<dyn Transport> {
        self.api.transport().clone()
    }

    /// Runs `fut` with this bot's transport as the task-local default.
    ///
    /// Use this when spawning detached tasks that make Bot API calls, so they do
    /// not depend on the process-wide fallback transport.
    pub async fn scope<T>(&self, fut: impl Future<Output = T>) -> T {
        scope_transport(self.transport(), fut).await
    }
}

impl Api {
    /// The transport used for Bot API calls.
    pub fn transport(&self) -> &Arc<dyn Transport> {
        &self.transport
    }
}
