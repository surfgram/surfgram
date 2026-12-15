use surfgram::testing::{chat, message, update, MockBot};
use surfgram::{ChatType, Message};

#[surfgram::on_message("/ping")]
async fn ping(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("pong").await?;
    Ok(())
}

#[tokio::test]
async fn dispatches_matching_handler() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);
    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("pong"));

    let handled = bot
        .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("/ping")))
        .await;

    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "pong");
}

#[tokio::test]
async fn dispatches_command_with_payload() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);
    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("pong"));

    let handled = bot
        .dispatch(update(2_i32).message(message(c, 0_i32, 1_i64).text("/ping payload")))
        .await;

    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "pong");
}
