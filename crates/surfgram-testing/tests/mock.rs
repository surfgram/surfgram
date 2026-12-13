use surfgram::testing::{chat, message, update, user, MockBot, MockTransport};
use surfgram::{ChatType, Message};

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("hi").await?;
    Ok(())
}

#[test]
fn fixtures_build_values() {
    let c = chat(1_i64, ChatType::Private).build();
    let m = message(c.clone(), 0_i32, 10_i64).text("hi").build();
    assert_eq!(m.text.as_deref(), Some("hi"));
    let u = update(5_i32).message(m).build();
    assert_eq!(u.update_id, 5);
    let _u = user("Ada", 7_i64, false).build();
}

#[test]
fn transport_starts_empty() {
    let t = MockTransport::new();
    assert_eq!(t.call_count(), 0);
    assert!(t.calls().is_empty());
}

#[tokio::test]
async fn mockbot_dispatches_and_records() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);

    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("hi"));

    let incoming = message(c.clone(), 0_i32, 1_i64)
        .text("/start")
        .from(user("Ada", 7_i64, false));
    let handled = bot.dispatch(update(1_i32).message(incoming)).await;

    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "hi");
    assert_eq!(bot.calls().len(), 1);
}
