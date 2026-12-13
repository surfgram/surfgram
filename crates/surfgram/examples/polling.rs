//! Polling configuration: timeout, update limit, the updates Telegram may
//! send, and the runtime concurrency limits.
//!
//! Run with `BOT_TOKEN=<token> cargo run -p surfgram --example polling`.

use surfgram::{Bot, Message};

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("polling").await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token)
        .max_concurrent_updates(32)
        .max_concurrent_handlers(128)
        .shutdown_timeout(std::time::Duration::from_secs(15))
        .start_polling()
        .timeout(30)
        .limit(200)
        .allowed_updates(["message", "callback_query"])
        .await?;
    Ok(())
}
