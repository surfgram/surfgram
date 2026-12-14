use crate::errors::ApiError;
use crate::media::upload::Attachment;
use crate::runtime::{BoxFuture, Error, Transport};
use reqwest::header::RETRY_AFTER;
use reqwest::multipart::{Form, Part};
use reqwest::{Client, Proxy, RequestBuilder, Response};
use serde_json::Value;
use std::any::Any;
use std::future::Future;
use std::time::{Duration, Instant};

const API_URL: &str = "https://api.telegram.org";

/// HTTP client tuning for [`HttpTransport`].
#[derive(Clone, Debug)]
pub struct HttpConfig {
    /// Total request timeout.
    pub timeout: Duration,
    /// TCP connection timeout.
    pub connect_timeout: Duration,
    /// Number of retries for retryable failures (network errors, 429, 5xx).
    pub max_retries: u32,
    /// Initial backoff before the first retry.
    pub initial_backoff: Duration,
    /// Upper bound for an individual backoff delay.
    pub max_backoff: Duration,
    /// `User-Agent` sent with every request.
    pub user_agent: String,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(60),
            connect_timeout: Duration::from_secs(10),
            max_retries: 3,
            initial_backoff: Duration::from_millis(500),
            max_backoff: Duration::from_secs(10),
            user_agent: concat!("surfgram/", env!("CARGO_PKG_VERSION")).to_string(),
        }
    }
}

pub struct HttpTransportBuilder {
    api_url: String,
    token: String,
    config: HttpConfig,
    proxy: Option<String>,
}

impl HttpTransportBuilder {
    pub fn new(token: impl AsRef<str>) -> Self {
        Self {
            api_url: API_URL.to_string(),
            token: token.as_ref().to_owned(),
            config: HttpConfig::default(),
            proxy: None,
        }
    }

    pub fn api_url(mut self, api_url: impl Into<String>) -> Self {
        self.api_url = api_url.into();
        self
    }

    pub fn config(mut self, config: HttpConfig) -> Self {
        self.config = config;
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.config.timeout = timeout;
        self
    }

    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.config.connect_timeout = timeout;
        self
    }

    pub fn max_retries(mut self, retries: u32) -> Self {
        self.config.max_retries = retries;
        self
    }

    pub fn initial_backoff(mut self, backoff: Duration) -> Self {
        self.config.initial_backoff = backoff;
        self
    }

    pub fn max_backoff(mut self, backoff: Duration) -> Self {
        self.config.max_backoff = backoff;
        self
    }

    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.config.user_agent = user_agent.into();
        self
    }

    pub fn proxy(mut self, proxy_url: impl Into<String>) -> Self {
        self.proxy = Some(proxy_url.into());
        self
    }

    pub fn build(self) -> Result<HttpTransport, Error> {
        HttpTransport::build(self.api_url, self.token, self.config, self.proxy)
    }
}

pub struct HttpTransport {
    client: Client,
    base_url: String,
    file_url: String,
    token: String,
    api_url: String,
    config: HttpConfig,
    proxy: Option<String>,
}

impl HttpTransport {
    /// Creates a transport with default timeouts and retry policy.
    ///
    /// # Panics
    ///
    /// Panics only if the underlying TLS stack cannot be initialized. Use
    /// [`HttpTransport::try_new`] or [`HttpTransport::builder`] to handle that
    /// error explicitly.
    pub fn new(token: impl AsRef<str>) -> Self {
        Self::try_new(token).expect("failed to build the HTTP client")
    }

    pub fn try_new(token: impl AsRef<str>) -> Result<Self, Error> {
        Self::builder(token).build()
    }

    pub fn builder(token: impl AsRef<str>) -> HttpTransportBuilder {
        HttpTransportBuilder::new(token)
    }

    pub fn with_api_url(api_url: impl AsRef<str>, token: impl AsRef<str>) -> Self {
        Self::builder(token)
            .api_url(api_url.as_ref())
            .build()
            .expect("failed to build the HTTP client")
    }

    pub fn with_api_url_and_config(
        api_url: impl AsRef<str>,
        token: impl AsRef<str>,
        config: HttpConfig,
    ) -> Result<Self, Error> {
        Self::builder(token)
            .api_url(api_url.as_ref())
            .config(config)
            .build()
    }

    pub fn with_proxy(mut self, proxy_url: impl AsRef<str>) -> Result<Self, Error> {
        self.proxy = Some(proxy_url.as_ref().to_owned());
        self.client = build_client(&self.config, self.proxy.as_deref())?;
        Ok(self)
    }

    fn build(
        api_url: String,
        token: String,
        config: HttpConfig,
        proxy: Option<String>,
    ) -> Result<Self, Error> {
        let client = build_client(&config, proxy.as_deref())?;
        let api_url = api_url.trim_end_matches('/').to_owned();
        Ok(Self {
            client,
            base_url: format!("{api_url}/bot{token}"),
            file_url: format!("{api_url}/file/bot{token}"),
            token,
            api_url,
            config,
            proxy,
        })
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn config(&self) -> &HttpConfig {
        &self.config
    }

    pub fn api_url(&self) -> &str {
        &self.api_url
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    async fn with_retries<T, F, Fut>(&self, method: &'static str, mut op: F) -> Result<T, Error>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, Error>>,
    {
        let mut attempt: u32 = 0;
        loop {
            match op().await {
                Ok(value) => return Ok(value),
                Err(error) if attempt < self.config.max_retries && error.is_retryable() => {
                    let can_retry = can_retry_method_error(method, &error);
                    if !can_retry {
                        return Err(error);
                    }
                    let delay = self.retry_delay(&error, attempt);
                    tracing::warn!(
                        method,
                        attempt = attempt + 1,
                        max_attempts = self.config.max_retries + 1,
                        delay_ms = delay.as_millis() as u64,
                        error = %error,
                        "retrying Telegram API request"
                    );
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                }
                Err(error) => return Err(error),
            }
        }
    }

    fn retry_delay(&self, error: &Error, attempt: u32) -> Duration {
        if let Some(delay) = error.retry_after() {
            return delay;
        }
        let backoff = self
            .config
            .initial_backoff
            .saturating_mul(2u32.saturating_pow(attempt))
            .min(self.config.max_backoff);
        // Small deterministic jitter (0.75..1.0) without pulling in an RNG dependency.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or_default();
        let factor = 0.75 + (nanos % 250) as f64 / 1000.0;
        backoff.mul_f64(factor)
    }

    async fn execute_once(
        &self,
        method: &'static str,
        request: RequestBuilder,
    ) -> Result<Value, Error> {
        let started = Instant::now();
        let response = request.send().await.map_err(map_reqwest)?;
        let status = response.status();
        let retry_after = parse_retry_after(&response);
        let bytes = response.bytes().await.map_err(map_reqwest)?;

        tracing::debug!(
            method,
            status = status.as_u16(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "Telegram API response"
        );

        let body: Value = match serde_json::from_slice(&bytes) {
            Ok(body) => body,
            Err(error) => {
                if !status.is_success() {
                    return Err(Error::Http {
                        status: status.as_u16(),
                        body: body_snippet(&bytes),
                        retry_after,
                    });
                }
                return Err(Error::Transport(format!(
                    "failed to decode the Telegram response as JSON: {error}"
                )));
            }
        };

        if !status.is_success() {
            if let Some(error) = decode_api_error(&body) {
                return Err(Error::Api(error));
            }
            return Err(Error::Http {
                status: status.as_u16(),
                body: body_snippet(&bytes),
                retry_after,
            });
        }

        Self::interpret(body)
    }

    fn interpret(body: Value) -> Result<Value, Error> {
        match body.get("ok").and_then(Value::as_bool) {
            Some(true) => Ok(body.get("result").cloned().unwrap_or(Value::Null)),
            Some(false) => match serde_json::from_value::<ApiError>(body) {
                Ok(err) => Err(Error::Api(err)),
                Err(error) => Err(Error::Transport(format!(
                    "failed to decode the error response: {error}"
                ))),
            },
            None => Err(Error::Transport("malformed response: missing `ok`".into())),
        }
    }
}

impl Transport for HttpTransport {
    fn send(&self, method: &'static str, params: Value) -> BoxFuture<'_, Result<Value, Error>> {
        Box::pin(async move {
            self.with_retries(method, || {
                let url = format!("{}/{}", self.base_url, method);
                let request = self.client.post(&url).json(&params);
                self.execute_once(method, request)
            })
            .await
        })
    }

    fn send_multipart(
        &self,
        method: &'static str,
        params: Value,
        files: Vec<Attachment>,
    ) -> BoxFuture<'_, Result<Value, Error>> {
        Box::pin(async move {
            self.with_retries(method, || {
                let params = params.clone();
                let files = files.clone();
                async move {
                    let url = format!("{}/{}", self.base_url, method);

                    let mut form = Form::new();
                    if let Value::Object(map) = params {
                        for (key, value) in map {
                            let text = match value {
                                Value::Null => continue,
                                Value::String(text) => text,
                                other => other.to_string(),
                            };
                            form = form.text(key, text);
                        }
                    }

                    for file in files {
                        let data = file.read().await?;
                        let mut part = Part::bytes(data).file_name(file.file_name());
                        if let Some(mime) = file.mime_type() {
                            part = part
                                .mime_str(mime)
                                .map_err(|e| Error::Transport(e.to_string()))?;
                        }
                        form = form.part(file.name().to_string(), part);
                    }

                    let request = self.client.post(&url).multipart(form);
                    self.execute_once(method, request).await
                }
            })
            .await
        })
    }

    fn download(&self, file_path: String) -> BoxFuture<'_, Result<Vec<u8>, Error>> {
        Box::pin(async move {
            self.with_retries("download", || {
                let url = format!("{}/{}", self.file_url, file_path.trim_start_matches('/'));
                async move {
                    let response = self.client.get(&url).send().await.map_err(map_reqwest)?;
                    let status = response.status();
                    let retry_after = parse_retry_after(&response);
                    let bytes = response.bytes().await.map_err(map_reqwest)?;
                    if !status.is_success() {
                        return Err(Error::Http {
                            status: status.as_u16(),
                            body: body_snippet(&bytes),
                            retry_after,
                        });
                    }
                    Ok(bytes.to_vec())
                }
            })
            .await
        })
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn build_client(config: &HttpConfig, proxy: Option<&str>) -> Result<Client, Error> {
    let mut builder = Client::builder()
        .timeout(config.timeout)
        .connect_timeout(config.connect_timeout)
        .pool_idle_timeout(Duration::from_secs(30))
        .user_agent(config.user_agent.clone());

    if let Some(proxy_url) = proxy {
        let proxy =
            Proxy::all(proxy_url).map_err(|e| Error::Transport(format!("invalid proxy: {e}")))?;
        builder = builder.proxy(proxy);
    }

    builder
        .build()
        .map_err(|e| Error::Transport(e.without_url().to_string()))
}

fn is_idempotent_method(method: &str) -> bool {
    matches!(
        method,
        "getUpdates"
            | "getMe"
            | "getWebhookInfo"
            | "getChat"
            | "getChatMember"
            | "getChatMemberCount"
            | "getChatAdministrators"
            | "getChatAdministratorsCount"
            | "getFile"
            | "getUserProfilePhotos"
            | "getMyCommands"
            | "getMyName"
            | "getMyDescription"
            | "getMyShortDescription"
            | "getMyDefaultAdministratorRights"
            | "getForumTopicIconStickers"
            | "getStickerSet"
            | "getCustomEmojiStickers"
            | "getGameHighScores"
            | "getBusinessConnection"
            | "getUserChatBoosts"
            | "download"
    ) || method.starts_with("get")
}

fn can_retry_method_error(method: &str, error: &Error) -> bool {
    let idempotent = is_idempotent_method(method);
    match error {
        // 429 is an explicit "retry later" signal; server did not process the request normally.
        Error::Api(api) => api.retry_after().is_some() || api.code() == 429 || (idempotent && (500..600).contains(&api.code())),
        Error::Http { status, .. } => *status == 429 || (idempotent && (500..600).contains(status)),
        // Network errors may happen after the request was sent; only retry idempotent methods.
        Error::Network(_) => idempotent,
        _ => false,
    }
}

fn map_reqwest(error: reqwest::Error) -> Error {
    let retryable = !error.is_builder()
        && (error.is_timeout() || error.is_connect() || error.is_request() || error.is_body());
    let message = error.without_url().to_string();
    if retryable {
        Error::Network(message)
    } else {
        Error::Transport(message)
    }
}

fn decode_api_error(body: &Value) -> Option<ApiError> {
    if body.get("ok").and_then(Value::as_bool) != Some(false) {
        return None;
    }
    serde_json::from_value(body.clone()).ok()
}

fn parse_retry_after(response: &Response) -> Option<Duration> {
    response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_secs)
}

fn body_snippet(bytes: &[u8]) -> String {
    const LIMIT: usize = 512;
    let text = String::from_utf8_lossy(bytes);
    let mut snippet: String = text.chars().take(LIMIT).collect();
    if text.chars().count() > LIMIT {
        snippet.push('…');
    }
    snippet
}
