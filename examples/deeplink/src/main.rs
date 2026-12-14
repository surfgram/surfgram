use surfgram::deeplink::{start_param, DeepLink};
use surfgram::{Bot, Message};

#[surfgram::on_message]
async fn start(message: Message, bot: Bot) -> Result<(), surfgram::Error> {
    if let Some(payload) = message.text.as_deref().and_then(start_param) {
        message.send_message(format!("payload: {payload}")).await?;
    } else {
        let me = bot.api.get_me().await?;
        let username = me.username.as_deref().unwrap_or("bot");
        let link = DeepLink::bot(username).start("hello").unwrap();
        message.send_message(format!("your link: {link}")).await?;
    }
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");
    Bot::new(token).start_polling().await?;
    Ok(())
}
