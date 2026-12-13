use surfgram::testing::{chat, message, update, MockBot};
use surfgram::{ChatType, Message, Path};

#[surfgram::on_message("/echo {word}")]
async fn echo(message: Message, Path((word,)): Path<(String,)>) -> Result<(), surfgram::Error> {
    message.send_message(word).await?;
    Ok(())
}

#[surfgram::on_message("/sum {a} {b}")]
async fn sum(
    message: Message,
    Path((a, b)): Path<(i64, i64)>,
) -> Result<(), surfgram::Error> {
    message.send_message((a + b).to_string()).await?;
    Ok(())
}

#[tokio::test]
async fn extracts_path_args() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);
    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("hello"));
    let handled = bot
        .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("/echo hello")))
        .await;
    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "hello");
}

#[tokio::test]
async fn extracts_multiple_numeric_args() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);
    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("5"));
    let handled = bot
        .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("/sum 2 3")))
        .await;
    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "5");
}
