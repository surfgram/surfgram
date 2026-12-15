use serde::{Deserialize, Serialize};
use surfgram::fsm::*;
use surfgram::{Bot, Message};

// For persistent storages (File/Redis) the state must be serializable.
// MemoryStorage works with any Fsm state.
#[derive(Fsm, Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Registration {
    Name,
    Age { name: String },
}

#[surfgram::on_message("/start")]
async fn start(message: Message, flow: Flow<Registration>) -> Result<(), surfgram::Error> {
    flow.set(Registration::Name).await;
    let _ = message.send_message("What's your name?").await?;
    Ok(())
}

#[on_state(Registration::Name)]
async fn on_name(message: Message, flow: Flow<Registration>) -> Result<(), surfgram::Error> {
    let name = message.text.as_deref().unwrap_or("friend").to_owned();
    flow.set(Registration::Age { name }).await;
    let _ = message.send_message("How old are you?").await?;
    Ok(())
}

#[on_state(Registration::Age { name })]
async fn on_age(message: Message, flow: Flow<Registration>) -> Result<(), surfgram::Error> {
    let _ = message
        .send_message(format!("Nice to meet you, {name}!"))
        .await?;
    flow.clear().await;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    // Storage is pluggable:
    // - default / in-memory:
    //   Bot::new(token).start_polling().await?;
    // - explicit in-memory:
    //   .plugin(FsmPlugin::new().memory())
    // - SQLite (persistent, feature "sqlite-storage"):
    //   .plugin(FsmPlugin::new().sqlite("fsm-state.db"))
    // - Redis (feature "redis-storage" on surfgram-fsm / surfgram):
    //   .plugin(FsmPlugin::new().redis_url("redis://127.0.0.1/")?)
    // You can also pass any custom storage: .plugin(FsmPlugin::new().storage(MyStorage))

    Bot::new(token)
        .plugin(FsmPlugin::new().memory().scope(Scope::User))
        .start_polling()
        .await?;
    Ok(())
}
