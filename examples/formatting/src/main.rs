use surfgram::formatting::prelude::*;
use surfgram::{Bot, InputMessageEntity, Message, SendMessageParamsParseMode};

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    let html = Html::new().heading(1, "Hello").bold("world").build();

    let markdown = MarkdownV2::new().bold("Hello").text(" world").build();

    let entities = Entities::new().bold("Hello").text(" world");
    let (text, entities): (String, Vec<InputMessageEntity>) = entities.into_parts();

    let _ = message
        .send_message(html)
        .parse_mode(SendMessageParamsParseMode::HTML)
        .await?;
    let _ = message
        .send_message(markdown)
        .parse_mode(SendMessageParamsParseMode::MarkdownV2)
        .await?;
    let _ = message.send_message(text).entities(entities).await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token).start_polling().await?;
    Ok(())
}
