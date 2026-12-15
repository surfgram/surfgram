//! Album (media group) collector plugin for surfgram.
//!
//! Telegram delivers media-group items as separate `message` updates sharing the
//! same `media_group_id`. This plugin buffers them, waits a short debounce, and
//! injects a single [`Album`] into the handler context.
//!
//! ```ignore
//! use surfgram::{Bot, Message};
//! use surfgram_albums::Album;
//!
//! #[surfgram::on_message]
//! async fn on_album(message: Message, album: Album) -> Result<(), surfgram::Error> {
//!     println!("album {} has {} items", album.media_group_id(), album.len());
//!     Ok(())
//! }
//! ```

extern crate self as surfgram_albums;
extern crate surfgram_core as surfgram;

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use surfgram::{
    Animation, Audio, Bot, BoxFuture, Context, Document, FromContext, Message, PhotoSize, Plugin,
    PluginFlow, Video, VideoNote, Voice,
};

/// One media item from an album message.
#[derive(Clone, Debug)]
pub enum AlbumMedia {
    Photo(Vec<PhotoSize>),
    Video(Video),
    Audio(Audio),
    Document(Document),
    Animation(Animation),
    VideoNote(VideoNote),
    Voice(Voice),
}

/// A collected Telegram media group (album).
#[derive(Clone, Debug)]
pub struct Album {
    media_group_id: String,
    messages: Vec<Message>,
}

impl Album {
    pub fn media_group_id(&self) -> &str {
        &self.media_group_id
    }

    /// Messages in the album, in arrival order.
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// Consumes the album and returns its messages.
    pub fn into_messages(self) -> Vec<Message> {
        self.messages
    }

    pub fn len(&self) -> usize {
        self.messages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    /// The first message (convenient for chat/id/caption access).
    pub fn first(&self) -> Option<&Message> {
        self.messages.first()
    }

    /// Caption from the first message that has one.
    pub fn caption(&self) -> Option<&str> {
        self.messages.iter().find_map(|m| m.caption.as_deref())
    }

    /// Caption entities from the first message that has them.
    pub fn caption_entities(&self) -> Option<&[surfgram::MessageEntity]> {
        self.messages
            .iter()
            .find_map(|m| m.caption_entities.as_deref())
    }

    /// All photo size sets in album order.
    pub fn photos(&self) -> Vec<&[PhotoSize]> {
        self.messages
            .iter()
            .filter_map(|m| m.photo.as_deref())
            .collect()
    }

    /// Best (largest) photo from each photo message, in album order.
    pub fn best_photos(&self) -> Vec<&PhotoSize> {
        self.messages
            .iter()
            .filter_map(|m| m.photo.as_deref())
            .filter_map(|sizes| {
                sizes
                    .iter()
                    .max_by_key(|s| (s.width, s.height, s.file_size.unwrap_or(0)))
            })
            .collect()
    }

    /// All videos in album order.
    pub fn videos(&self) -> Vec<&Video> {
        self.messages
            .iter()
            .filter_map(|m| m.video.as_deref())
            .collect()
    }

    /// All audios in album order.
    pub fn audios(&self) -> Vec<&Audio> {
        self.messages
            .iter()
            .filter_map(|m| m.audio.as_deref())
            .collect()
    }

    /// All documents in album order.
    pub fn documents(&self) -> Vec<&Document> {
        self.messages
            .iter()
            .filter_map(|m| m.document.as_deref())
            .collect()
    }

    /// All animations in album order.
    pub fn animations(&self) -> Vec<&Animation> {
        self.messages
            .iter()
            .filter_map(|m| m.animation.as_deref())
            .collect()
    }

    /// All video notes in album order.
    pub fn video_notes(&self) -> Vec<&VideoNote> {
        self.messages
            .iter()
            .filter_map(|m| m.video_note.as_deref())
            .collect()
    }

    /// All voice messages in album order.
    pub fn voices(&self) -> Vec<&Voice> {
        self.messages
            .iter()
            .filter_map(|m| m.voice.as_deref())
            .collect()
    }

    /// Typed media items in album order (one per message, when present).
    pub fn media(&self) -> Vec<AlbumMedia> {
        self.messages
            .iter()
            .filter_map(|m| {
                if let Some(photo) = m.photo.clone() {
                    return Some(AlbumMedia::Photo(photo));
                }
                if let Some(video) = m.video.clone() {
                    return Some(AlbumMedia::Video(*video));
                }
                if let Some(audio) = m.audio.clone() {
                    return Some(AlbumMedia::Audio(*audio));
                }
                if let Some(document) = m.document.clone() {
                    return Some(AlbumMedia::Document(*document));
                }
                if let Some(animation) = m.animation.clone() {
                    return Some(AlbumMedia::Animation(*animation));
                }
                if let Some(video_note) = m.video_note.clone() {
                    return Some(AlbumMedia::VideoNote(*video_note));
                }
                m.voice.clone().map(|voice| AlbumMedia::Voice(*voice))
            })
            .collect()
    }
}

impl FromContext for Album {
    fn from_context(ctx: &Context) -> BoxFuture<'_, Option<Self>> {
        Box::pin(async move {
            ctx.injected
                .get(&TypeId::of::<Album>())
                .and_then(|v| v.downcast_ref::<Album>())
                .cloned()
        })
    }
}

#[derive(Default)]
struct BufferEntry {
    messages: Vec<Message>,
    seq: u64,
}

#[derive(Default)]
struct State {
    groups: HashMap<String, BufferEntry>,
}

/// Collects media-group messages and injects a completed [`Album`].
pub struct AlbumsPlugin {
    latency: Duration,
    state: Arc<Mutex<State>>,
}

impl AlbumsPlugin {
    /// Default debounce is 800ms (enough for Telegram to deliver all album parts).
    pub fn new() -> Self {
        Self {
            latency: Duration::from_millis(800),
            state: Arc::new(Mutex::new(State::default())),
        }
    }

    /// Sets debounce latency for grouping album parts.
    pub fn latency(mut self, latency: Duration) -> Self {
        self.latency = latency;
        self
    }
}

impl Default for AlbumsPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for AlbumsPlugin {
    fn install(&self, _bot: &Bot) {}

    fn before_update<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, PluginFlow> {
        Box::pin(async move {
            let Some(message) = ctx.update().message.clone().map(|m| *m) else {
                return PluginFlow::Continue;
            };
            let Some(group_id) = message.media_group_id.clone() else {
                return PluginFlow::Continue;
            };

            let seq = {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let entry = state.groups.entry(group_id.clone()).or_default();
                entry.messages.push(message);
                entry.seq += 1;
                entry.seq
            };

            tokio::time::sleep(self.latency).await;

            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let Some(entry) = state.groups.get(&group_id) else {
                return PluginFlow::Block;
            };
            if entry.seq != seq {
                return PluginFlow::Block;
            }
            let Some(entry) = state.groups.remove(&group_id) else {
                return PluginFlow::Block;
            };

            ctx.injected.insert(
                TypeId::of::<Album>(),
                Box::new(Album {
                    media_group_id: group_id,
                    messages: entry.messages,
                }) as Box<dyn Any + Send + Sync>,
            );

            PluginFlow::Continue
        })
    }

    fn id(&self) -> Option<&'static str> {
        Some("albums")
    }
}

fn install_default_albums(bot: &Bot) {
    let _ = bot.clone().plugin(AlbumsPlugin::new());
}

inventory::submit! {
    surfgram::CompileTimePlugin::new("albums", install_default_albums)
}
