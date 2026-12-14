use surfgram::{Bot, Message};

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    message.send_message("Hello from a webhook!").await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");
    let secret = std::env::var("WEBHOOK_SECRET").expect("WEBHOOK_SECRET is not set");
    let url = std::env::var("WEBHOOK_URL").expect("WEBHOOK_URL is not set");

    Bot::new(token)
        .start_webhook(url)
        .secret(secret)
        .bind("0.0.0.0:8080")
        .path("/telegram")
        .health_path("/health")
        .max_connections(128)
        .allowed_updates(["message", "callback_query"])
        .await?;
    Ok(())
}
