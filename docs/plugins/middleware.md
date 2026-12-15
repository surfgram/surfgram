# Middleware

Middleware runs before handlers. It can inject values or stop an update.

```toml
[dependencies]
surfgram = { version = "0.2", features = ["middleware"] }
```

> Use a recent `surfgram` release that includes this feature.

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

<details>
<summary>What's going on here</summary>

- `#[middleware]` registers an async function that runs before handlers.
- Middleware arguments are injected by type (`Message`, `Bot`, state, etc.), same as handlers.
- `Some(UserName(...))` stores a value for this update. Any handler asking for `UserName` gets it (DI).
- `None` blocks the update; matching handlers are not called.
- `#[middleware(order = 10)]` sets priority (higher runs first).

</details>