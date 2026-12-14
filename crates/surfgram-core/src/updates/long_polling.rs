use crate::runtime::{set_default_transport, BoxFuture, Error};
use crate::updates::dispatch::Dispatcher;
use crate::Bot;
use std::future::{Future, IntoFuture};
use std::time::Duration;
use tracing::{debug, warn};

const POLL_TIMEOUT: i32 = 30;
const RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

impl Bot {
    pub fn start_polling(self) -> Polling {
        Polling {
            bot: self,
            timeout: None,
            limit: None,
            allowed_updates: None,
            delete_webhook_on_start: None,
            shutdown: None,
        }
    }
}

pub struct Polling {
    bot: Bot,
    timeout: Option<i32>,
    limit: Option<i32>,
    allowed_updates: Option<Vec<String>>,
    delete_webhook_on_start: Option<bool>,
    shutdown: Option<BoxFuture<'static, ()>>,
}

impl Polling {
    pub fn timeout(mut self, seconds: i32) -> Self {
        self.timeout = Some(seconds);
        self
    }

    pub fn limit(mut self, limit: i32) -> Self {
        self.limit = Some(limit);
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

    /// Calls `deleteWebhook` before starting the polling loop.
    ///
    /// Telegram refuses `getUpdates` while a webhook is active, so this is
    /// useful for deployments that switch from webhooks to polling.
    pub fn delete_webhook_on_start(mut self, drop_pending_updates: bool) -> Self {
        self.delete_webhook_on_start = Some(drop_pending_updates);
        self
    }

    /// Replaces the default `Ctrl+C` shutdown signal.
    ///
    /// The future must complete when the bot should stop. In-flight handlers
    /// are drained for [`Bot::shutdown_timeout`].
    pub fn shutdown_on<F>(mut self, future: F) -> Self
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.shutdown = Some(Box::pin(future));
        self
    }

    async fn run(self) -> Result<(), Error> {
        let Polling {
            bot,
            timeout,
            limit,
            allowed_updates,
            delete_webhook_on_start,
            shutdown,
        } = self;

        set_default_transport(bot.api.transport().clone());

        if let Some(drop_pending_updates) = delete_webhook_on_start {
            let params = serde_json::json!({ "drop_pending_updates": drop_pending_updates });
            if let Err(error) = bot.api.transport().send("deleteWebhook", params).await {
                warn!(error = %error, "failed to delete the webhook before polling");
            }
        }

        let dispatcher = Dispatcher::new(&bot.config);
        let poll_timeout = timeout.unwrap_or(POLL_TIMEOUT);
        let mut offset: i32 = 0;
        let mut attempt: u32 = 0;

        let shutdown = shutdown.unwrap_or_else(|| {
            Box::pin(async {
                let _ = tokio::signal::ctrl_c().await;
            })
        });
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);
        let shutdown_task = tokio::spawn(async move {
            shutdown.await;
            let _ = shutdown_tx.send(true);
        });

        debug!("bot started (long polling)");

        'poll: loop {
            let mut request = bot.api.get_updates().timeout(poll_timeout).offset(offset);
            if let Some(n) = limit {
                request = request.limit(n);
            }
            if let Some(ref updates) = allowed_updates {
                request = request.allowed_updates(updates.clone());
            }

            let result = tokio::select! {
                _ = wait_for_shutdown(&mut shutdown_rx) => {
                    debug!("bot shutting down");
                    break;
                }
                result = request.into_future() => result,
            };

            match result {
                Ok(updates) => {
                    attempt = 0;
                    for update in updates {
                        debug!(update_id = update.update_id, "received update");
                        offset = offset.max(update.update_id.saturating_add(1));
                        tokio::select! {
                            _ = wait_for_shutdown(&mut shutdown_rx) => {
                                debug!("bot shutting down");
                                break 'poll;
                            }
                            _ = dispatcher.spawn_update(update, bot.clone()) => {}
                        }
                    }
                }
                Err(error) if error.is_retryable() => {
                    let delay = retry_delay(&error, attempt);
                    attempt = attempt.saturating_add(1);
                    warn!(
                        error = %error,
                        delay_ms = delay.as_millis() as u64,
                        "getUpdates failed"
                    );
                    tokio::select! {
                        _ = wait_for_shutdown(&mut shutdown_rx) => {
                            debug!("bot shutting down");
                            break;
                        }
                        _ = tokio::time::sleep(delay) => {}
                    }
                }
                Err(error) => {
                    warn!(error = %error, "getUpdates failed with non-retryable error");
                    shutdown_task.abort();
                    if !dispatcher.shutdown().await {
                        warn!("some handlers were aborted during shutdown");
                    }
                    return Err(error);
                }
            }
        }

        shutdown_task.abort();

        if !dispatcher.shutdown().await {
            warn!("some handlers were aborted during shutdown");
        }

        Ok(())
    }
}

async fn wait_for_shutdown(rx: &mut tokio::sync::watch::Receiver<bool>) {
    loop {
        if *rx.borrow() {
            return;
        }
        if rx.changed().await.is_err() {
            return;
        }
    }
}

impl IntoFuture for Polling {
    type Output = Result<(), Error>;
    type IntoFuture = BoxFuture<'static, Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.run())
    }
}

fn retry_delay(error: &Error, attempt: u32) -> Duration {
    if let Some(delay) = error.retry_after() {
        return delay;
    }

    let backoff = RETRY_DELAY
        .saturating_mul(2u32.saturating_pow(attempt))
        .min(MAX_RETRY_DELAY);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    let factor = 0.75 + (nanos % 250) as f64 / 1000.0;
    backoff.mul_f64(factor)
}
