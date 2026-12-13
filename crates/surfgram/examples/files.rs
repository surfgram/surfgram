//! File uploads and downloads.
//!
//! `Upload::path`/`Upload::bytes` feed multipart upload methods such as
//! `sendDocument`; received files (`PhotoSize`, `Document`) implement
//! `HasFile` and can be downloaded with the `Download` trait.
//!
//! Run with `BOT_TOKEN=<token> cargo run -p surfgram --example files`.

use surfgram::{Bot, Download, Message, Upload};

fn any_message(_message: &Message) -> bool {
    true
}

#[surfgram::on_message(any_message)]
async fn files(message: Message) -> Result<(), surfgram::Error> {
    if let Some(photo) = message.photo.as_ref().and_then(|photos| photos.last()) {
        let bytes = photo.download().await?;
        message
            .send_message(format!("downloaded photo: {} bytes", bytes.len()))
            .await?;
    }

    if let Some(document) = message.document.as_ref() {
        let path = std::env::temp_dir().join("surfgram-download");
        document.download_to(&path).await?;
        let bytes = tokio::fs::read(&path)
            .await
            .map_err(|e| surfgram::Error::Transport(e.to_string()))?;
        message
            .send_document(Upload::bytes(bytes).file_name("downloaded.txt"))
            .await?;
    }

    Ok(())
}

#[surfgram::on_message("/send")]
async fn send(message: Message) -> Result<(), surfgram::Error> {
    let path = std::env::temp_dir().join("surfgram-upload.txt");
    tokio::fs::write(&path, b"uploaded from a Path")
        .await
        .map_err(|e| surfgram::Error::Transport(e.to_string()))?;
    let upload = Upload::path(&path).file_name("surfgram-upload.txt");
    let _ = message.send_document(upload).await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token).start_polling().await?;
    Ok(())
}
