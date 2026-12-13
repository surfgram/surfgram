# surfgram

Minimal typed Telegram Bot API framework for Rust.

## Example

```rust
use surfgram::{Bot, Message};

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("Hello world!").await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");
    Bot::new(token).start_polling().await?;
    Ok(())
}
```

## Examples

Each example is a separate crate in `examples/` and takes `BOT_TOKEN` (except `testing`).

```bash
cargo run -p hello
cargo run -p updates
cargo run -p extractors
cargo run -p polling
cargo run -p webhook
cargo run -p files
cargo run -p formatting
cargo run -p fsm
cargo run -p middleware
cargo run -p callback_codec
cargo run -p testing
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)