use crate::runtime::{set_default_transport, BoxFuture, Error};
use crate::updates::dispatch::Dispatcher;
use crate::{Bot, Update};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Router,
};
use std::future::{Future, IntoFuture};
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::{debug, warn};

const SECRET_HEADER: &str = "X-Telegram-Bot-Api-Secret-Token";
const DEFAULT_BODY_LIMIT: usize = 1024 * 1024;

impl Bot {
    pub fn start_webhook(self, url: impl Into<String>) -> Webhook {
        Webhook {
            bot: self,
            url: url.into(),
            secret_token: None,
            bind: "0.0.0.0:8080".into(),
            max_connections: None,
            allowed_updates: None,
            drop_pending_updates: None,
            path: None,
            health_path: Some("/health".into()),
            body_limit: DEFAULT_BODY_LIMIT,
            delete_on_shutdown: false,
            shutdown: None,
        }
    }

    pub fn serve_webhook(self, bind: impl Into<String>) -> WebhookServer {
        WebhookServer {
            bot: self,
            bind: bind.into(),
            secret_token: None,
            path: None,
            health_path: Some("/health".into()),
            body_limit: DEFAULT_BODY_LIMIT,
            shutdown: None,
        }
    }
}

pub struct Webhook {
    bot: Bot,
    url: String,
    secret_token: Option<String>,
    bind: String,
    max_connections: Option<i32>,
    allowed_updates: Option<Vec<String>>,
    drop_pending_updates: Option<bool>,
    path: Option<String>,
    health_path: Option<String>,
    body_limit: usize,
    delete_on_shutdown: bool,
    shutdown: Option<BoxFuture<'static, ()>>,
}

impl Webhook {
    pub fn secret(mut self, token: impl Into<String>) -> Self {
        self.secret_token = Some(token.into());
        self
    }

    pub fn bind(mut self, addr: impl Into<String>) -> Self {
        self.bind = addr.into();
        self
    }

    pub fn max_connections(mut self, n: i32) -> Self {
        self.max_connections = Some(n);
        self
    }

    pub fn allowed_updates<I, S>(mut self, updates: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed_updates = Some(updates.into_iter().map(Into::into).collect());
        self
    }

    pub fn drop_pending_updates(mut self, yes: bool) -> Self {
        self.drop_pending_updates = Some(yes);
        self
    }

    /// The local HTTP path that accepts updates. Defaults to `/` and `/webhook`.
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(normalize_path(path.into()));
        self
    }

    /// Health-check endpoint. Defaults to `/health`; pass `None`-like empty string to disable.
    pub fn health_path(mut self, path: impl Into<String>) -> Self {
        let path = path.into();
        self.health_path = (!path.is_empty()).then(|| normalize_path(path));
        self
    }

    /// Maximum accepted webhook request body.
    pub fn body_limit(mut self, bytes: usize) -> Self {
        self.body_limit = bytes.max(1024);
        self
    }

    /// Calls `deleteWebhook` when the local server stops.
    pub fn delete_on_shutdown(mut self, yes: bool) -> Self {
        self.delete_on_shutdown = yes;
        self
    }

    /// Replaces the default `Ctrl+C` shutdown signal.
    pub fn shutdown_on<F>(mut self, future: F) -> Self
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.shutdown = Some(Box::pin(future));
        self
    }

    async fn run(self) -> Result<(), Error> {
        let Webhook {
            bot,
            url,
            secret_token,
            bind,
            max_connections,
            allowed_updates,
            drop_pending_updates,
            path,
            health_path,
            body_limit,
            delete_on_shutdown,
            shutdown,
        } = self;

        let (listener, app, dispatcher) = prepare(
            bot.clone(),
            &bind,
            secret_token.clone(),
            path,
            health_path,
            body_limit,
        )
        .await?;

        let mut req = bot.api.set_webhook(url);
        if let Some(token) = secret_token.as_deref() {
            req = req.secret_token(token);
        }
        if let Some(n) = max_connections {
            req = req.max_connections(n);
        }
        if let Some(updates) = allowed_updates {
            req = req.allowed_updates(updates);
        }
        if let Some(yes) = drop_pending_updates {
            req = req.drop_pending_updates(yes);
        }
        if let Err(error) = req.await {
            if !dispatcher.shutdown().await {
                warn!("some handlers were aborted during webhook startup failure");
            }
            return Err(error);
        }

        let delete_bot = bot.clone();
        let result = run_server(listener, app, dispatcher, shutdown).await;

        if delete_on_shutdown {
            let params = serde_json::json!({ "drop_pending_updates": false });
            if let Err(error) = delete_bot
                .api
                .transport()
                .send("deleteWebhook", params)
                .await
            {
                warn!(error = %error, "failed to delete the webhook during shutdown");
            }
        }

        result
    }
}

impl IntoFuture for Webhook {
    type Output = Result<(), Error>;
    type IntoFuture = BoxFuture<'static, Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.run())
    }
}

pub struct WebhookServer {
    bot: Bot,
    bind: String,
    secret_token: Option<String>,
    path: Option<String>,
    health_path: Option<String>,
    body_limit: usize,
    shutdown: Option<BoxFuture<'static, ()>>,
}

impl WebhookServer {
    pub fn secret(mut self, token: impl Into<String>) -> Self {
        self.secret_token = Some(token.into());
        self
    }

    pub fn bind(mut self, addr: impl Into<String>) -> Self {
        self.bind = addr.into();
        self
    }

    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(normalize_path(path.into()));
        self
    }

    pub fn health_path(mut self, path: impl Into<String>) -> Self {
        let path = path.into();
        self.health_path = (!path.is_empty()).then(|| normalize_path(path));
        self
    }

    pub fn body_limit(mut self, bytes: usize) -> Self {
        self.body_limit = bytes.max(1024);
        self
    }

    pub fn shutdown_on<F>(mut self, future: F) -> Self
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.shutdown = Some(Box::pin(future));
        self
    }

    async fn run(self) -> Result<(), Error> {
        let WebhookServer {
            bot,
            bind,
            secret_token,
            path,
            health_path,
            body_limit,
            shutdown,
        } = self;

        serve(
            bot,
            bind,
            secret_token,
            path,
            health_path,
            body_limit,
            shutdown,
        )
        .await
    }
}

impl IntoFuture for WebhookServer {
    type Output = Result<(), Error>;
    type IntoFuture = BoxFuture<'static, Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.run())
    }
}

async fn prepare(
    bot: Bot,
    bind: &str,
    secret_token: Option<String>,
    path: Option<String>,
    health_path: Option<String>,
    body_limit: usize,
) -> Result<(tokio::net::TcpListener, Router, Arc<Dispatcher>), Error> {
    set_default_transport(bot.api.transport().clone());

    let dispatcher = Dispatcher::new(&bot.config);
    let state = WebhookState {
        bot: Arc::new(bot),
        secret_token: secret_token.map(Arc::<str>::from),
        dispatcher: dispatcher.clone(),
    };

    let health_route = health_path.filter(|health| match path.as_deref() {
        Some(path) => path != health,
        None => health != "/" && health != "/webhook",
    });

    let mut router = Router::new();
    match path {
        Some(path) => {
            router = router.route(&path, post(handle_update));
        }
        None => {
            router = router
                .route("/", post(handle_update))
                .route("/webhook", post(handle_update))
                .fallback(handle_update);
        }
    }
    if let Some(health_path) = health_route {
        router = router.route(&health_path, get(health));
    }

    let router = router
        .layer(DefaultBodyLimit::max(body_limit))
        .with_state(state);

    let addr: SocketAddr = bind
        .parse()
        .map_err(|e| Error::Transport(format!("invalid webhook bind address: {e}")))?;

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| Error::Transport(format!("failed to bind webhook server: {e}")))?;

    Ok((listener, router, dispatcher))
}

async fn run_server(
    listener: tokio::net::TcpListener,
    router: Router,
    dispatcher: Arc<Dispatcher>,
    shutdown: Option<BoxFuture<'static, ()>>,
) -> Result<(), Error> {
    let addr = listener
        .local_addr()
        .map_err(|e| Error::Transport(format!("failed to read webhook bind address: {e}")))?;
    debug!("bot started (webhook on {addr})");

    let shutdown = shutdown.unwrap_or_else(|| {
        Box::pin(async {
            let _ = tokio::signal::ctrl_c().await;
        })
    });

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown)
        .await
        .map_err(|e| Error::Transport(format!("webhook server error: {e}")))?;

    if !dispatcher.shutdown().await {
        warn!("some handlers were aborted during shutdown");
    }

    Ok(())
}

async fn serve(
    bot: Bot,
    bind: String,
    secret_token: Option<String>,
    path: Option<String>,
    health_path: Option<String>,
    body_limit: usize,
    shutdown: Option<BoxFuture<'static, ()>>,
) -> Result<(), Error> {
    let (listener, router, dispatcher) =
        prepare(bot, &bind, secret_token, path, health_path, body_limit).await?;
    run_server(listener, router, dispatcher, shutdown).await
}

#[derive(Clone)]
struct WebhookState {
    bot: Arc<Bot>,
    secret_token: Option<Arc<str>>,
    dispatcher: Arc<Dispatcher>,
}

async fn handle_update(
    State(state): State<WebhookState>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    if let Some(expected) = &state.secret_token {
        let provided = headers.get(SECRET_HEADER).and_then(|v| v.to_str().ok());
        if !secret_matches(expected.as_ref(), provided) {
            return StatusCode::UNAUTHORIZED;
        }
    }

    let update: Update = match serde_json::from_slice(&body) {
        Ok(update) => update,
        Err(error) => {
            warn!(error = %error, "invalid webhook update payload");
            return StatusCode::BAD_REQUEST;
        }
    };

    debug!(update_id = update.update_id, "received update");

    if !state
        .dispatcher
        .try_spawn_update(update, (*state.bot).clone())
    {
        warn!("webhook is at capacity; asking Telegram to retry");
        return StatusCode::SERVICE_UNAVAILABLE;
    }

    StatusCode::OK
}

async fn health() -> &'static str {
    "ok"
}

fn secret_matches(expected: &str, provided: Option<&str>) -> bool {
    let Some(provided) = provided else {
        return false;
    };
    let expected = expected.as_bytes();
    let provided = provided.as_bytes();
    if expected.len() != provided.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in expected.iter().zip(provided) {
        diff |= a ^ b;
    }
    diff == 0
}

fn normalize_path(path: String) -> String {
    if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    }
}

#[cfg(test)]
#[path = "../../tests/unit/webhooks.rs"]
mod tests;
