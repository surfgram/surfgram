//! Streaming draft responses for surfgram.
//!
//! Telegram drafts are ephemeral previews while a message is being generated.
//! You must send a final message at the end to persist it.
//!
//! ```ignore
//! use surfgram::stream::MessageStreamExt;
//!
//! let mut stream = message.stream_text("draft-1");
//! stream.push("Hello").await?;
//! stream.push(", world").await?;
//! let _final = stream.finish().await?; // sends normal message
//! ```

extern crate self as surfgram_stream;
extern crate surfgram_core as surfgram;

use std::time::{Duration, Instant};
use surfgram::Message;

/// Extension methods for streaming draft responses from a message.
pub trait MessageStreamExt {
    /// Starts a plain-text draft stream.
    fn stream_text(&self, draft_id: impl Into<String>) -> TextDraftStream;
}

impl MessageStreamExt for Message {
    fn stream_text(&self, draft_id: impl Into<String>) -> TextDraftStream {
        TextDraftStream::new(self.clone(), draft_id)
    }
}

/// A plain-text Telegram draft stream.
///
/// Call [`push`](Self::push) / [`set_text`](Self::set_text) to update the draft,
/// then [`finish`](Self::finish) to send the final persistent message.
pub struct TextDraftStream {
    message: Message,
    draft_id: String,
    text: String,
    min_interval: Duration,
    last_sent: Option<Instant>,
}

impl TextDraftStream {
    pub fn new(message: Message, draft_id: impl Into<String>) -> Self {
        Self {
            message,
            draft_id: draft_id.into(),
            text: String::new(),
            min_interval: Duration::from_millis(300),
            last_sent: None,
        }
    }

    /// Minimum interval between draft updates (throttling).
    pub fn min_interval(mut self, interval: Duration) -> Self {
        self.min_interval = interval;
        self
    }

    pub fn draft_id(&self) -> &str {
        &self.draft_id
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the full draft text and sends an update (respecting throttle).
    pub async fn set_text(&mut self, text: impl Into<String>) -> Result<(), surfgram::Error> {
        self.text = text.into();
        self.flush(false).await
    }

    /// Appends text and sends an update (respecting throttle).
    pub async fn push(&mut self, chunk: impl AsRef<str>) -> Result<(), surfgram::Error> {
        self.text.push_str(chunk.as_ref());
        self.flush(false).await
    }

    /// Forces sending the current draft immediately.
    pub async fn flush_now(&mut self) -> Result<(), surfgram::Error> {
        self.flush(true).await
    }

    async fn flush(&mut self, force: bool) -> Result<(), surfgram::Error> {
        if self.text.is_empty() {
            return Ok(());
        }
        if self
            .draft_id
            .parse::<i64>()
            .ok()
            .filter(|v| *v != 0)
            .is_none()
        {
            return Err(surfgram::Error::Transport(
                "draft_id must be a non-zero integer".to_string(),
            ));
        }
        if !force {
            if let Some(last) = self.last_sent {
                if last.elapsed() < self.min_interval {
                    return Ok(());
                }
            }
        }
        self.message
            .send_message_draft(self.draft_id.clone())
            .text(self.text.clone())
            .await?;
        self.last_sent = Some(Instant::now());
        Ok(())
    }

    /// Sends the final persistent message (Telegram requires a normal send at the end).
    pub async fn finish(mut self) -> Result<Message, surfgram::Error> {
        // Draft preview is best-effort; the final message must still be sent.
        let _ = self.flush(true).await;
        let msg = self.message.send_message(self.text.clone()).await?;
        Ok(msg)
    }

    /// Returns current text without sending a final message.
    pub fn into_text(self) -> String {
        self.text
    }
}

/// Convenience constructor.
pub fn text_stream(message: &Message, draft_id: impl Into<String>) -> TextDraftStream {
    TextDraftStream::new(message.clone(), draft_id)
}
