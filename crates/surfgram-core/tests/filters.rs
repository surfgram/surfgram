use surfgram::testing::{chat, message, update, MockBot};
use surfgram::{ChatType, Message};

fn has_hello(message: &Message) -> bool {
    message
        .text
        .as_deref()
        .is_some_and(|t| t.contains("hello"))
}

#[surfgram::on_message(has_hello)]
async fn hello(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("matched").await?;
    Ok(())
}

#[surfgram::on_message("hi*")]
async fn prefix(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("prefix").await?;
    Ok(())
}

#[tokio::test]
async fn predicate_filter_matches() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);
    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("matched"));
    let handled = bot
        .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("say hello")))
        .await;
    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "matched");
}

#[tokio::test]
async fn wildcard_prefix_matches() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);
    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("prefix"));
    let handled = bot
        .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("hiya")))
        .await;
    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "prefix");
}
