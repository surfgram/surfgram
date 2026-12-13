//! `Path<...>` captures. A pattern with placeholders (`"/echo {word}"`)
//! extracts the captured text into the handler's `Path` argument. The inner
//! type is deserialized from the captures.
//!
//! Run with `BOT_TOKEN=<token> cargo run -p surfgram --example extractors`.

use surfgram::{Bot, Message, Path, PathRejection};

#[surfgram::on_message("/echo {word}")]
async fn echo(message: Message, Path((word,)): Path<(String,)>) -> Result<(), surfgram::Error> {
    message.send_message(format!("you said: {word}")).await?;
    Ok(())
}

#[surfgram::on_message("/kick {user_id} {reason}")]
async fn kick(
    message: Message,
    Path((user_id, reason)): Path<(i64, String)>,
) -> Result<(), surfgram::Error> {
    message
        .send_message(format!("user {} ({reason})", user_id))
        .await?;
    Ok(())
}

#[surfgram::on_message("/opt {a}")]
async fn opt(message: Message, mode: Option<Path<(i64,)>>) -> Result<(), surfgram::Error> {
    if let Some(Path((id,))) = mode {
        message.send_message(format!("id: {id}")).await?;
    }
    Ok(())
}

#[surfgram::on_message("/res {a}")]
async fn res(
    message: Message,
    mode: Result<Path<(i64,)>, PathRejection>,
) -> Result<(), surfgram::Error> {
    if let Ok(Path((id,))) = mode {
        message.send_message(format!("id: {id}")).await?;
    }
    Ok(())
}

#[derive(Clone)]
struct Settings {
    name: String,
}

#[surfgram::on_message("/settings")]
async fn settings(message: Message, mode: Settings) -> Result<(), surfgram::Error> {
    message
        .send_message(format!("Hello, {}!", mode.name))
        .await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token)
        .state(Settings { name: "Ada".into() })
        .start_polling()
        .await?;
    Ok(())
}
