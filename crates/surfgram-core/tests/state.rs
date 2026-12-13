use surfgram::testing::{chat, message, update, MockBot};
use surfgram::{ChatType, Message};

#[derive(Clone)]
struct Greeting(String);

#[surfgram::on_message("/hi")]
async fn hi(message: Message, greeting: Greeting) -> Result<(), surfgram::Error> {
    message.send_message(greeting.0).await?;
    Ok(())
}

#[tokio::test]
async fn injects_state() {
    let bot = MockBot::new().state(Greeting("hello".into()));
    let c = chat(1_i64, ChatType::Private);
    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("hello"));
    let handled = bot
        .dispatch(update(1_i32).message(message(c, 0_i32, 1_i64).text("/hi")))
        .await;
    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "hello");
}
