//! Every update kind has an `#[on_<field>]` macro. Matching is done by a
//! string pattern, a prefix wildcard, or a predicate function. Handlers may
//! take the typed payload, a `Bot`, and return `Result`.
//!
//! Run with `BOT_TOKEN=<token> cargo run -p surfgram --example updates`.

use surfgram::{
    Bot, CallbackQuery, ChatMemberUpdated, InlineQuery, InlineQueryResult,
    InlineQueryResultArticle, InputMessageContent, InputTextMessageContent, Message,
};

fn is_urgent(message: &Message) -> bool {
    message
        .text
        .as_deref()
        .is_some_and(|text| text.starts_with("!!"))
}

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message
        .send_message("Commands: /ping, /stop, or type hello.")
        .await?;
    Ok(())
}

#[surfgram::on_message(is_urgent)]
async fn urgent(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("This message is urgent!").await?;
    Ok(())
}

#[surfgram::on_message("hel*")]
async fn hello_prefix(message: Message) -> Result<(), surfgram::Error> {
    if let Some(text) = &message.text {
        message.send_message(format!("you typed: {text}")).await?;
    }
    Ok(())
}

#[surfgram::on_message("/config")]
async fn config(bot: Bot) -> Result<(), surfgram::Error> {
    println!(
        "shutdown_timeout: {:?}",
        bot.runtime_config().shutdown_timeout
    );
    Ok(())
}

#[surfgram::on_callback_query]
async fn callback(query: CallbackQuery) -> Result<(), surfgram::Error> {
    let data = query.data.clone().unwrap_or_default();
    let _ = query
        .answer_callback_query()
        .text(format!("callback: {data}"))
        .await?;
    Ok(())
}

#[surfgram::on_inline_query]
async fn inline(query: InlineQuery) -> Result<(), surfgram::Error> {
    let content = InputMessageContent::from(InputTextMessageContent::new("Inline result"));
    let result: InlineQueryResult =
        InlineQueryResultArticle::new("1", content, "Inline result").into();
    let _ = query.answer_inline_query(vec![result]).await?;
    Ok(())
}

#[surfgram::on_chat_member]
async fn member(update: ChatMemberUpdated) -> Result<(), surfgram::Error> {
    println!("chat {} got a member update", update.chat.id);
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token).start_polling().await?;
    Ok(())
}
