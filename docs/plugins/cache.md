# Cache

In-memory cache for updates.

```toml
[dependencies]
surfgram = { version = "0.1", features = ["cache"] }
```

> Use a recent `surfgram` release that includes this feature.

```rust
use surfgram::cache::Cache;
use surfgram::Message;

async fn handler(message: Message, cache: Cache) -> Result<(), surfgram::Error> {
    if let Some(user) = message.from.as_ref().and_then(|u| cache.user(u.id)) {
        let name = user.first_name;
        message.send_message(format!("seen user: {name}")).await?;
    }
    Ok(())
}
```

<details>
<summary>What's going on here</summary>

- `CachePlugin` stores messages, callback queries, users, and chats in memory.
- The plugin is installed by default when the `cache` feature is linked.
- `Cache` is a handler extractor (`cache: Cache`).
- `cache.message(chat_id, message_id)` returns a cached message.
- `cache.callback_query(id)` / `cache.seen_callback_query(id)` work with callback query ids.
- `cache.user(id)` and `cache.chat(id)` return cached objects.
- Use `Bot::new(token).plugin(CachePlugin::new().capacity(2048))` to change per-map capacity.

</details>