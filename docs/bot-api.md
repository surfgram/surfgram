# Bot and API

## Bot

```rust
use std::time::Duration;
use surfgram::Bot;

let bot = Bot::new("TOKEN")
    .max_concurrent_updates(64)
    .max_concurrent_handlers(256)
    .shutdown_timeout(Duration::from_secs(10));
```

- `state(value)` stores app state by type. Handlers can ask for it as an argument.
- `plugin(...)` installs a plugin explicitly (useful when you need to configure it).
- `with_http_config(...)` / `with_proxy(...)` configure the built-in HTTP transport.
- `with_transport(...)` replaces the transport (used by tests/mocks).

## Calling Telegram methods

Methods are generated from the official Bot API schema. You can call them in three ways.

From an update object (chat/message ids are filled in):

```rust
use surfgram::Message;

async fn handler(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("hello").await?;
    Ok(())
}
```

From `bot.api` (or `bot`):

```rust
bot.api.send_message(chat_id, "hello").await?;
bot.api.get_me().await?;
```

As a typed params builder:

```rust
use surfgram::SendMessageParams;

let params = SendMessageParams::new(chat_id, "hello");
bot.api.send_message_params(params).await?;
```

Most calls return a builder. Set optional fields, then `.await`:

```rust
message
    .send_message("hello")
    .parse_mode(surfgram::SendMessageParamsParseMode::HTML)
    .disable_notification(true)
    .await?;
```

Method/type names follow the Bot API (`sendMessage` -> `send_message` / `SendMessageParams`, `ChatMemberUpdated` -> `ChatMemberUpdated`, etc.). If you know the Telegram method name, the Rust name is the same in snake_case.

## Files

Upload:

```rust
use surfgram::{Message, Upload};

async fn send(message: Message) -> Result<(), surfgram::Error> {
    let doc = Upload::bytes(b"hello".to_vec()).file_name("hello.txt");
    message.send_document(doc).await?;

    // from disk:
    // let photo = Upload::path("photo.jpg");
    // message.send_photo(photo).await?;
    Ok(())
}
```

Download:

```rust
use surfgram::{Download, Message};

async fn save(message: Message) -> Result<(), surfgram::Error> {
    if let Some(doc) = message.document.as_ref() {
        let bytes = doc.download().await?;
        let _ = bytes;

        // or save to a path:
        // doc.download_to("out.bin").await?;
    }
    Ok(())
}
```

`Download` works for file-carrying types (`Document`, `PhotoSize`, etc.). `HasFile` exposes the file id.

## Errors

API calls return `Result<T, surfgram::Error>`.

- `Error::Api { error }` - Telegram returned an API error (`error.description`, `error.error_code`).
- `Error::Http { status, body, retry_after }` - non-API HTTP error.
- `Error::Network` / `Error::Transport` - request/transport failures.
- `Error::Deserialize` - response decode failed.

Helpers:

```rust
if err.is_retryable() {
    if let Some(delay) = err.retry_after() {
        tokio::time::sleep(delay).await;
    }
}
```

## Polling

```rust
bot.start_polling()
    .timeout(30)                 // long-poll timeout (seconds)
    .limit(100)                  // max updates per request
    .allowed_updates(["message", "callback_query"])
    .drop_pending_updates(true)
    .await?;
```

## Webhook

```rust
bot.start_webhook("https://example.com/telegram")
    .secret("secret")
    .bind("0.0.0.0:8080")
    .path("/telegram")
    .health_path("/health")
    .max_connections(100)
    .allowed_updates(["message"])
    .await?;
```

`start_webhook(...)` configures Telegram and starts a local server. Use `serve_webhook(...)` when the webhook is already configured on Telegram side and you only need to listen locally.