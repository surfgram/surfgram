use surfgram::{Bot, Message, Path};

#[derive(Clone)]
struct Prefix(String);

#[surfgram::middleware]
async fn inject_prefix(_message: Message) -> Option<Prefix> {
    Some(Prefix("mw".into()))
}

fn is_hi(message: &Message) -> bool {
    message.text.as_deref() == Some("hi")
}

#[surfgram::on_message(is_hi)]
async fn hi(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("hello").await?;
    Ok(())
}

#[surfgram::on_message("/echo {word}")]
async fn echo(message: Message, Path((word,)): Path<(String,)>) -> Result<(), surfgram::Error> {
    message.send_message(word).await?;
    Ok(())
}

#[surfgram::on_message("/mix {n}")]
async fn mix(
    message: Message,
    Path((n,)): Path<(i64,)>,
    prefix: Prefix,
) -> Result<(), surfgram::Error> {
    message.send_message(format!("{}:{n}", prefix.0)).await?;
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
    async fn predicate_handler_matches() {
        let bot = MockBot::new();
        let c = chat(1_i64, ChatType::Private);
        bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("hello"));

        let handled = bot
            .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("hi")))
            .await;

        assert!(handled);
        assert_eq!(bot.last_send_message().expect("send").text, "hello");
    }

    #[tokio::test]
    async fn path_argument_is_extracted() {
        let bot = MockBot::new();
        let c = chat(1_i64, ChatType::Private);
        bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("pong"));

        let handled = bot
            .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("/echo pong")))
            .await;

        assert!(handled);
        assert_eq!(bot.last_send_message().expect("send").text, "pong");
    }

    #[tokio::test]
    async fn middleware_and_path_work_together() {
        let bot = MockBot::new().middleware(super::inject_prefix);
        let c = chat(1_i64, ChatType::Private);
        bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("mw:7"));

        let handled = bot
            .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("/mix 7")))
            .await;

        assert!(handled);
        assert_eq!(bot.last_send_message().expect("send").text, "mw:7");
    }
}
