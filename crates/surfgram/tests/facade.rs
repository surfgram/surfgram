//! Plugins used through the `surfgram` facade, exactly as a user who enables
//! Cargo features would use them: macros expand to the facade re-exports and
//! every plugin links without an explicit `Bot::plugin` call.

#![cfg(all(
    feature = "fsm",
    feature = "middleware",
    feature = "callback-codec",
    feature = "testing"
))]

use surfgram::fsm::{Flow, Fsm};
use surfgram::middleware::middleware;
use surfgram::testing::{chat, message, update, user, MockBot};
use surfgram::CallbackData as _;
use surfgram::{ChatType, Message};

#[derive(Clone)]
struct Username(String);

#[middleware]
async fn remember_username(message: Message) -> Option<Username> {
    let name = message.from.as_ref()?.first_name.clone();
    Some(Username(name))
}

#[derive(Fsm, Clone, serde::Serialize, serde::Deserialize)]
enum Registration {
    Name,
}

#[surfgram::on_message("/hello")]
async fn hello(message: Message, username: Username) -> Result<(), surfgram::Error> {
    message
        .send_message(format!("Hello, {}!", username.0))
        .await?;
    Ok(())
}

#[surfgram::on_message("/register")]
async fn register(message: Message, flow: Flow<Registration>) -> Result<(), surfgram::Error> {
    flow.set(Registration::Name).await;
    message.send_message("What is your name?").await?;
    Ok(())
}

#[surfgram::on_state(Registration::Name)]
async fn name(message: Message, _flow: Flow<Registration>) -> Result<(), surfgram::Error> {
    message
        .send_message(format!("name: {}", message.text.as_deref().unwrap_or("")))
        .await?;
    Ok(())
}

#[derive(surfgram::CallbackData, Debug, PartialEq)]
#[callback(prefix = "product", version = 1)]
enum Product {
    Open { id: u64 },
}

#[test]
fn callback_data_derive_is_reexported() {
    let data = Product::Open { id: 123 }.encode().expect("fits 64 bytes");
    assert_eq!(data, "product.1.0.3f");
    assert_eq!(Product::decode(&data).unwrap(), Product::Open { id: 123 });
}

#[tokio::test]
async fn middleware_is_installed_by_the_feature() {
    let bot = MockBot::new();
    let chat = chat(1_i64, ChatType::Private);

    bot.on_send_message(message(chat.clone(), 0_i32, 2_i64).text("Hello, Ada!"));
    let incoming = message(chat, 0_i32, 1_i64)
        .text("/hello")
        .from(user("Ada", 7_i64, false));
    assert!(bot.dispatch(update(1_i32).message(incoming)).await);
    assert_eq!(bot.last_send_message().expect("send").text, "Hello, Ada!");
}

#[tokio::test]
async fn fsm_is_installed_by_the_feature() {
    let bot = MockBot::new();
    let chat = chat(1_i64, ChatType::Private);
    let sender = user("Ada", 7_i64, false);

    bot.on_send_message(message(chat.clone(), 0_i32, 2_i64).text("What is your name?"));
    let incoming = message(chat.clone(), 0_i32, 1_i64)
        .text("/register")
        .from(sender.clone());
    assert!(bot.dispatch(update(1_i32).message(incoming)).await);
    assert_eq!(
        bot.last_send_message().expect("send").text,
        "What is your name?"
    );

    // `on_state` routes the next message because the plugin remembered the
    // state in the first update.
    bot.on_send_message(message(chat.clone(), 0_i32, 4_i64).text("name: Ada"));
    let incoming = message(chat, 0_i32, 3_i64).text("Ada").from(sender);
    assert!(bot.dispatch(update(2_i32).message(incoming)).await);
    assert_eq!(bot.last_send_message().expect("send").text, "name: Ada");
}
