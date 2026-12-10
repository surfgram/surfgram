use surfgram::{Bot, Message};

#[derive(Clone)]
struct Prefix(String);

#[surfgram::middleware]
async fn add_prefix(_message: Message) -> Option<Prefix> {
    Some(Prefix("hi".into()))
}

#[surfgram::on_message("/start")]
async fn start(message: Message, prefix: Prefix) -> Result<(), surfgram::Error> {
    message.send_message(format!("{}!", prefix.0)).await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");
    Bot::new(token).start_polling().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use surfgram::testing::{chat, message, update, MockBot};
    use surfgram::ChatType;

    #[tokio::test]
    async fn middleware_injects_state_into_handler() {
        let bot = MockBot::new().middleware(super::add_prefix);
        let chat = chat(1_i64, ChatType::Private);

        bot.on_send_message(message(chat.clone(), 0_i32, 2_i64).text("hi!"));

        let handled = bot
            .dispatch(update(1_i32).message(message(chat, 0_i32, 1_i64).text("/start")))
            .await;

        assert!(handled);
        let sent = bot.last_send_message().expect("sendMessage");
        assert_eq!(sent.text, "hi!");
    }
}
