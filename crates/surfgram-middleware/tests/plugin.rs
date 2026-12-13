//! Compile-time middleware plugin: linking `surfgram-middleware` installs the
//! registered middlewares on every new bot, without a `Bot::plugin` call.

use surfgram::testing::{chat, message, update, user, MockBot};
use surfgram::ChatType;
use surfgram::Message;
use surfgram_middleware::middleware;

#[derive(Clone)]
struct Username(String);

#[derive(Clone)]
struct Allow;

/// Injects `Username` for every update, taken from the message sender.
#[middleware]
async fn remember_username(message: Message) -> Option<Username> {
    let name = message.from.as_ref()?.first_name.clone();
    Some(Username(name))
}

/// Blocks updates whose text is `/block`; for other updates it injects a
/// harmless `Allow` value.
#[middleware]
async fn block(message: Message) -> Option<Allow> {
    if message.text.as_deref() == Some("/block") {
        return None;
    }
    Some(Allow)
}

#[surfgram::on_message("/start")]
async fn start(message: Message, username: Username) -> Result<(), surfgram::Error> {
    message
        .send_message(format!("Hello, {}!", username.0))
        .await?;
    Ok(())
}

#[surfgram::on_message("/block")]
async fn block_handler(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("blocked handler").await?;
    Ok(())
}

#[test]
fn middleware_plugin_collects_registered_middlewares() {
    let plugin = surfgram_middleware::MiddlewarePlugin::new();
    assert!(
        plugin.middlewares().len() >= 2,
        "expected the registered middlewares to be collected"
    );
}

#[test]
fn middleware_plugin_registers_itself() {
    // Touching the crate forces the rlib to be linked into this test binary.
    let _ = surfgram_middleware::MiddlewarePlugin::new();
    let names: Vec<_> = inventory::iter::<surfgram::CompileTimePlugin>()
        .map(|plugin| plugin.name)
        .collect();
    assert!(
        names.contains(&"middleware"),
        "surfgram-middleware did not register its plugin: {names:?}"
    );
}

#[tokio::test]
async fn middleware_injects_username_into_the_handler() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);
    bot.on_send_message(message(c.clone(), 0_i32, 2_i64).text("Hello, Ada!"));

    let incoming = message(c, 0_i32, 1_i64)
        .text("/start")
        .from(user("Ada", 7_i64, false));

    let handled = bot.dispatch(update(1_i32).message(incoming)).await;
    assert!(handled);
    assert_eq!(bot.last_send_message().expect("send").text, "Hello, Ada!");
}

#[tokio::test]
async fn middleware_blocking_stops_the_handlers() {
    let bot = MockBot::new();
    let c = chat(1_i64, ChatType::Private);

    let incoming = message(c, 0_i32, 1_i64)
        .text("/block")
        .from(user("Ada", 7_i64, false));

    let handled = bot.dispatch(update(1_i32).message(incoming)).await;
    assert!(handled);
    assert!(
        bot.calls().is_empty(),
        "a blocking middleware must stop the update's handlers"
    );
}
