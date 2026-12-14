use surfgram::stream::MessageStreamExt;
use surfgram::{Bot, Message};
use std::time::Duration;

#[surfgram::on_message("/stream")]
async fn stream_demo(message: Message) -> Result<(), surfgram::Error> {
    let mut stream = message
        .stream_text("1")
        .min_interval(Duration::from_millis(300));

    for chunk in ["Hello", ", ", "this ", "is ", "a streamed ", "response!"] {
        stream.push(chunk).await?;
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    let _final = stream.finish().await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");
    Bot::new(token).start_polling().await?;
    Ok(())
}
