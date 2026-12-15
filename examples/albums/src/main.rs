use surfgram::{Album, AlbumMedia, Bot, Message};

#[surfgram::on_message]
async fn on_album(message: Message, album: Album) -> Result<(), surfgram::Error> {
    let caption = album.caption().unwrap_or("<no caption>");
    let mut lines = vec![format!(
        "Album {}: {} items, caption: {caption}",
        album.media_group_id(),
        album.len()
    )];

    for media in album.media() {
        match media {
            AlbumMedia::Photo(sizes) => {
                let best = sizes.iter().max_by_key(|s| s.width * s.height);
                if let Some(p) = best {
                    lines.push(format!(
                        "photo {}x{} file_id={}",
                        p.width, p.height, p.file_id
                    ));
                }
            }
            AlbumMedia::Video(v) => lines.push(format!("video file_id={}", v.file_id)),
            AlbumMedia::Audio(a) => lines.push(format!("audio file_id={}", a.file_id)),
            AlbumMedia::Document(d) => lines.push(format!("document file_id={}", d.file_id)),
            AlbumMedia::Animation(a) => lines.push(format!("animation file_id={}", a.file_id)),
            AlbumMedia::VideoNote(v) => lines.push(format!("video_note file_id={}", v.file_id)),
            AlbumMedia::Voice(v) => lines.push(format!("voice file_id={}", v.file_id)),
        }
    }

    let _ = message.send_message(lines.join("\n")).await?;
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token).start_polling().await?;
    Ok(())
}
