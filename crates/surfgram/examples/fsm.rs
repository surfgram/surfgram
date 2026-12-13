//! Finite-state machines: a `/start` command opens a registration flow for
//! the user; `on_state` handlers run for the current state.
//!
//! Run with `BOT_TOKEN=<token> cargo run -p surfgram --example fsm --features fsm`.
//! (The `fsm` feature is required.)

use surfgram::fsm::{Flow, Fsm};
use surfgram::{Bot, Message};

#[derive(Fsm, Clone, Debug, PartialEq)]
enum Registration {
    Name,
    Age { name: String },
}

#[surfgram::on_message("/start")]
async fn start(message: Message, flow: Flow<Registration>) {
    flow.set(Registration::Name).await;
    message.send_message("What is your name?").await.ok();
}

#[surfgram::on_state(Registration::Name)]
async fn name(message: Message, flow: Flow<Registration>) {
    let Some(text) = message.text.clone() else {
        return;
    };
    flow.set(Registration::Age { name: text }).await;
    message.send_message("How old are you?").await.ok();
}

#[surfgram::on_state(Registration::Age { name })]
async fn age(message: Message, _flow: Flow<Registration>) {
    message.send_message(format!("{name}...")).await.ok();
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token).start_polling().await?;
    Ok(())
}
