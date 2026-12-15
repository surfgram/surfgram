# surfgram-middleware

Middleware plugin for surfgram.

Middleware runs before handlers for an update. It can inject values into handler arguments or block the update.

```toml
[dependencies]
surfgram = { version = "0.2", features = ["middleware"] }
```

```rust
use surfgram::middleware::middleware;
use surfgram::Message;

#[derive(Clone)]
struct UserName(String);

#[middleware]
async fn load_user(message: Message) -> Option<UserName> {
    Some(UserName(message.from.as_ref()?.first_name.clone()))
}

#[surfgram::on_message("/start")]
async fn start(message: Message, user: UserName) -> Result<(), surfgram::Error> {
    message.send_message(format!("hi {}", user.0)).await?;
    Ok(())
}
```

Notes:

- Middleware arguments are resolved by type (same DI model as handlers).
- `Some(value)` injects `value` for matching handlers.
- `None` blocks the update.
- `#[middleware(order = 10)]` controls execution order (higher runs first).
- The plugin installs automatically when the crate is linked.