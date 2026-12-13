//! MockBot demo: queue a typed response, dispatch an update, and inspect
//! the recorded calls.
//!
//! Run with `cargo run -p surfgram --example testing --features testing`.

use surfgram::testing::{chat, message, update, user, MockBot};
use surfgram::ChatType;
use surfgram::Message;

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("Hello from the mock!").await?;
    Ok(())
}

#[tokio::main]
async fn main() {
    let bot = MockBot::new();
    let chat = chat(1_i64, ChatType::Private);

    // Queue the reply for the next sendMessage call.
    bot.on_send_message(message(chat.clone(), 0_i32, 2_i64).text("Hello from the mock!"));

    // Dispatch a /start message from a user.
    let incoming = message(chat.clone(), 0_i32, 1_i64)
        .text("/start")
        .from(user("Ada", 7_i64, false));
    let handled = bot.dispatch(update(1_i32).message(incoming)).await;
    println!("handled: {handled}");

    // Every Bot API call the handler made is recorded.
    println!("recorded calls: {}", bot.calls().len());
}
