# surfgram-testing

Testing utilities for surfgram.

Lets you run handlers without Telegram by using a mock transport.

```toml
[dev-dependencies]
surfgram = { version = "0.1", features = ["testing"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

```rust
use surfgram::testing::{chat, message, update, MockBot};
use surfgram::ChatType;

let bot = MockBot::new();
let c = chat(1_i64, ChatType::Private);
bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("ok"));

let _handled = bot.dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("/start"))).await;
assert_eq!(bot.last_send_message().expect("sendMessage").text, "ok");
```

Notes:

- Queue API responses before dispatch (`on_*` helpers or `answer::<M>()`).
- `dispatch(...)` runs the normal handler/plugin path.
- Use `calls()` / typed `last_*()` helpers to assert outgoing requests.