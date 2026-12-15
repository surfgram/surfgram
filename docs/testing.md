# Testing

Run handlers without Telegram.

```toml
[dev-dependencies]
surfgram = { version = "0.2", features = ["testing"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

```rust
use surfgram::testing::{chat, message, update, user, MockBot};
use surfgram::{ChatType, Message};

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("hi").await?;
    Ok(())
}

#[tokio::test]
async fn start_replies() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);

    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("hi"));

    let incoming = message(c.clone(), 0_i32, 1_i64)
        .text("/start")
        .from(user("Ada", 7_i64, false));
    let handled = bot.dispatch(update(1_i32).message(incoming)).await;

    assert!(handled);
    assert_eq!(bot.last_send_message().expect("sendMessage").text, "hi");
}
```

<details>
<summary>What's going on here</summary>

- `MockBot` is a bot with a mock transport (no network).
- `on_send_message(...)` queues the next API response.
- `dispatch(...)` runs the real handler + plugin path.
- `last_send_message()` / `calls()` let you inspect what the handler sent.

</details>