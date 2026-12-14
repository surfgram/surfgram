# surfgram-cache

In-memory cache plugin for surfgram bots.

It caches data seen in updates:

- messages by `(chat_id, message_id)`
- callback queries by callback query id
- users by user id
- chats by chat id

```rust
use surfgram::cache::Cache;
use surfgram::Message;

async fn handler(message: Message, cache: Cache) -> Result<(), surfgram::Error> {
    if let Some(prev) = cache.message(message.chat.id, message.message_id - 1) {
        let text = prev.text.as_deref().unwrap_or("<no text>");
        message.send_message(format!("previous: {text}")).await?;
    }
    Ok(())
}
```

## Configure

```rust
use surfgram::Bot;
use surfgram::cache::CachePlugin;

let bot = Bot::new(token).plugin(CachePlugin::new().capacity(2048));
```

## Notes

- Cache is in-memory and process-local.
- Capacity is per map (messages, callback queries, users, chats).
- The plugin is installed by default when the `cache` feature/crate is linked; use `Bot::plugin(CachePlugin::...)` to override capacity.