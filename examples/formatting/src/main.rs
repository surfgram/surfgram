use surfgram::formatting::prelude::*;
use surfgram::{Bot, InputMessageEntity, Message};

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    // Rich message (HTML): the builder plugs directly into send_rich_message.
    let rich = Html::new()
        .heading(1, "Surfgram formatting")
        .paragraph(
            Html::new()
                .bold("bold")
                .text(" ")
                .italic("italic")
                .text(" ")
                .underline("underline")
                .text(" ")
                .strikethrough("strike")
                .text(" ")
                .spoiler("spoiler"),
        )
        .text("Link: ")
        .link("Telegram Bot API", "https://core.telegram.org/bots/api")
        .line()
        .text("Mention: ")
        .mention("user #1", 1)
        .line()
        .text("Custom emoji: ")
        .custom_emoji("5368324170671202286", "👍")
        .line()
        .blockquote("Blockquote (can contain formatted text).")
        .expandable_blockquote("Expandable blockquote (hidden until tapped).")
        .pre_language("rust", "fn main() {\n    println!(\"hello\");\n}");

    let _ = message.send_rich_message(rich).await?;

    // Entities (Telegram rich text spans, UTF-16 offsets, no escaping needed).
    // Safest for untrusted text and supports the full Bot API entity set.
    let entities = Entities::new()
        .bold("Entities")
        .text(": ")
        .mention("@alice")
        .text(" ")
        .hashtag("#rust")
        .text(" ")
        .cashtag("$USD")
        .text(" ")
        .bot_command("/start")
        .text(" ")
        .url("https://example.com")
        .text(" ")
        .email("hi@example.com")
        .text(" ")
        .phone_number("+1-212-555-0123")
        .line()
        .text_mention("text mention", 1)
        .text(" ")
        .custom_emoji("5368324170671202286", "👍")
        .text(" ")
        .date_time("today", 1_700_000_000, "dD")
        .line()
        .blockquote("entity blockquote")
        .line()
        .expandable_blockquote("entity expandable blockquote");

    // Nested/overlapping entities are possible via raw spans (same text range).
    let nested = Entities::new()
        .text("nested: bold+italic")
        .span(8, 11, EntityKind::Bold)
        .span(8, 11, EntityKind::Italic);

    let (text, entities): (String, Vec<InputMessageEntity>) = entities.into_parts();
    let (nested_text, nested_entities): (String, Vec<InputMessageEntity>) = nested.into_parts();

    let _ = message.send_message(text).entities(entities).await?;
    let _ = message
        .send_message(nested_text)
        .entities(nested_entities)
        .await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token).start_polling().await?;
    Ok(())
}
