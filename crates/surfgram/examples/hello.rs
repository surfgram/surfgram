use surfgram::{Bot, Message};

#[surfgram::on_message("/start")]
async fn start_cmd(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("Hello world!").await?;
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
    use super::*;
    use surfgram::testing::{chat, message, update, MockBot};
    use surfgram::ChatType;

    #[tokio::test]
    async fn start_command_sends_hello() {
        let bot = MockBot::new();
        let chat = chat(1_i64, ChatType::Private);

        let incoming = message(chat.clone(), 0_i32, 1_i64).text("/start");
        let reply = message(chat, 0_i32, 2_i64).text("Hello world!");

        bot.on_send_message(reply);

        let handled = bot.dispatch(update(1_i32).message(incoming)).await;

        assert!(handled);
        let sent = bot.last_send_message().expect("sendMessage call");
        assert_eq!(sent.text, "Hello world!");
    }
}
