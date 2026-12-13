# Handlers

Handlers are async functions registered with an attribute macro.

```rust
use surfgram::Message;

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("hi").await?;
    Ok(())
}
```

<details>
<summary>What's going on here</summary>

- `#[surfgram::on_message("/start")]` attaches a message handler with a command pattern.
- `message: Message` is injected into the handler. surfgram resolves handler arguments by type (this is the same mechanism used for `Bot`, state, `Path`, and plugin values).
- `Result<(), surfgram::Error>` lets you use `?` for API calls.

</details>

## Patterns

- `"/start"`  -  command (`/start`, `/start@bot`, `/start args`)
- `"hello"`  -  exact text
- `"hel*"`  -  prefix
- no pattern  -  any update of that kind

## Predicates

```rust
use surfgram::Message;

fn is_urgent(message: &Message) -> bool {
    message.text.as_deref().is_some_and(|t| t.starts_with("!!"))
}

#[surfgram::on_message(is_urgent)]
async fn urgent(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("urgent").await?;
    Ok(())
}
```

## Path arguments

```rust
use surfgram::{Message, Path};

#[surfgram::on_message("/echo {word}")]
async fn echo(message: Message, Path((word,)): Path<(String,)>) -> Result<(), surfgram::Error> {
    message.send_message(word).await?;
    Ok(())
}
```

`Option<Path<...>>` and `Result<Path<...>, PathRejection>` are also supported.

## Handler arguments (DI)

Arguments are resolved by type:

- update payload (`Message`, `CallbackQuery`, ...)
- `Bot`
- `Path<...>` / `Option<Path<...>>` / `Result<Path<...>, _>`
- app state added with `Bot::state(...)`
- values injected by plugins/middleware

```rust
use surfgram::{Bot, Message};

#[derive(Clone)]
struct AppName(String);

#[surfgram::on_message("/name")]
async fn name(message: Message, bot: Bot, app: AppName) -> Result<(), surfgram::Error> {
    let _ = bot;
    message.send_message(app.0).await?;
    Ok(())
}

// Bot::new(token).state(AppName("demo".into()))
```

## Other updates

There is an `on_<update_field>` macro for each Bot API update field (`on_callback_query`, `on_inline_query`, etc.).

## Polling and webhook

```rust
Bot::new(token).start_polling().await?;
```

```rust
Bot::new(token)
    .start_webhook("https://example.com/telegram")
    .secret("secret")
    .bind("0.0.0.0:8080")
    .path("/telegram")
    .await?;
```

Use `serve_webhook(...)` when you only need a local server.