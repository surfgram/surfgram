use surfgram::cache::Cache;
use surfgram::{Bot, Message};

#[surfgram::on_message("/start")]
async fn start(message: Message, cache: Cache) -> Result<(), surfgram::Error> {
    let seen = message
        .from
        .as_ref()
        .and_then(|u| cache.user(u.id))
        .is_some();
    let status = if seen { "seen before" } else { "first time" };
    message
        .send_message(format!("user cache: {status}"))
        .await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");
    Bot::new(token).start_polling().await?;
    Ok(())
}
