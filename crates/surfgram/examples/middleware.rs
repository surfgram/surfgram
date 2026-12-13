//! Middleware as a plugin: `#[middleware]` functions run before the
//! handlers of every update. `Some(value)` injects the value into the
//! handlers; `None` blocks the update.
//!
//! Run with `BOT_TOKEN=<token> cargo run -p surfgram --example middleware --features middleware`.
//! (The `middleware` feature is required.)

use surfgram::middleware::middleware;
use surfgram::{Bot, Message};

#[derive(Clone)]
struct Username(String);

#[derive(Clone)]
struct UserId(i64);

// Higher `order` runs first.
#[middleware(order = 10)]
async fn remember_username(message: Message) -> Option<Username> {
    let name = message.from.as_ref()?.first_name.clone();
    Some(Username(name))
}

#[middleware(order = 20)]
async fn remember_user_id(message: Message) -> Option<UserId> {
    let id = message.from.as_ref()?.id;
    Some(UserId(id))
}

// Blocks the update for the `/maintenance` command.
#[middleware]
async fn maintenance(message: Message) -> Option<()> {
    if message.text.as_deref() == Some("/maintenance") {
        None
    } else {
        Some(())
    }
}

#[surfgram::on_message("/start")]
async fn start(message: Message, username: Username, user: UserId) -> Result<(), surfgram::Error> {
    message
        .send_message(format!("Hello, {}! (id {})", username.0, user.0))
        .await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token).start_polling().await?;
    Ok(())
}
