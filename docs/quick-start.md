# Quick start

```toml
[dependencies]
surfgram = "0.2"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

```rust
use surfgram::{Bot, Message};

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("Hello!").await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");
    Bot::new(token).start_polling().await?;
    Ok(())
}
```

```bash
BOT_TOKEN=... cargo run
```

<details>
<summary>What's going on here</summary>

- `use surfgram::{Bot, Message};` brings in the bot client and the message type.
- `#[surfgram::on_message("/start")]` registers this function as a handler for messages matching `/start`.
- `async fn start(message: Message) -> Result<(), surfgram::Error>` is the handler. The `Message` argument is injected by surfgram (handler arguments are resolved by type).
- `message.send_message("Hello!").await?;` calls the Telegram Bot API and waits for the response.
- `#[surfgram::bot]` turns `async fn main()` into a normal `main()` that starts a Tokio runtime.
- `std::env::var("BOT_TOKEN")...` reads the token from the environment.
- `Bot::new(token).start_polling().await?;` creates a bot and starts long polling.

</details>