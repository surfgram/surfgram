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
    groups: HashMap<(i64, String), BufferEntry>,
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
            let message = ctx
                .update()
                .message
                .clone()
                .map(|m| *m)
                .or_else(|| ctx.update().channel_post.clone().map(|m| *m));
            let Some(message) = message else {
                return PluginFlow::Continue;
            };
            let Some(group_id) = message.media_group_id.clone() else {
                return PluginFlow::Continue;
            };
            let key = (message.chat.id, group_id.clone());

            let seq = {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let entry = state.groups.entry(key.clone()).or_default();
                entry.messages.push(message);
                entry.seq += 1;
                entry.seq
            };

            tokio::time::sleep(self.latency).await;

            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let Some(entry) = state.groups.get(&key) else {
                return PluginFlow::Block;
            };
            if entry.seq != seq {
                return PluginFlow::Block;
            }
            let Some(mut entry) = state.groups.remove(&key) else {
                return PluginFlow::Block;
            };
            entry.messages.sort_by_key(|m| m.message_id);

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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use surfgram::{State, Update};

    fn msg_update(
        update_id: i64,
        media_group_id: &str,
        message_id: i64,
        caption: Option<&str>,
    ) -> Update {
        let mut value = json!({
            "update_id": update_id,
            "message": {
                "message_id": message_id,
                "date": 1,
                "chat": {"id": 100, "type": "private"},
                "from": {"id": 1, "is_bot": false, "first_name": "u"},
                "media_group_id": media_group_id,
                "photo": [{"file_id": format!("f{message_id}"), "file_unique_id": format!("u{message_id}"), "width": 1, "height": 1}]
            }
        });
        if let Some(caption) = caption {
            value["message"]["caption"] = json!(caption);
        }
        serde_json::from_value(value).unwrap()
    }

    fn plain_update(update_id: i64) -> Update {
        serde_json::from_value(json!({
            "update_id": update_id,
            "message": {
                "message_id": 1,
                "date": 1,
                "chat": {"id": 100, "type": "private"},
                "text": "hi"
            }
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn passes_non_album_message() {
        let plugin = AlbumsPlugin::new().latency(Duration::from_millis(10));
        let bot = Bot::new("123:TEST");
        let mut ctx = Context::for_dispatch(plain_update(1), bot, State::new());
        let flow = plugin.before_update(&mut ctx).await;
        assert!(matches!(flow, PluginFlow::Continue));
        assert!(!ctx.injected.contains_key(&TypeId::of::<Album>()));
    }

    #[tokio::test]
    async fn collects_album_and_injects_once() {
        let plugin = Arc::new(AlbumsPlugin::new().latency(Duration::from_millis(30)));
        let bot = Bot::new("123:TEST");

        let p1 = plugin.clone();
        let b1 = bot.clone();
        let h1 = tokio::spawn(async move {
            let mut ctx =
                Context::for_dispatch(msg_update(1, "g1", 10, Some("cap")), b1, State::new());
            p1.before_update(&mut ctx).await
        });

        let p2 = plugin.clone();
        let b2 = bot.clone();
        let h2 = tokio::spawn(async move {
            let mut ctx = Context::for_dispatch(msg_update(2, "g1", 11, None), b2, State::new());
            p2.before_update(&mut ctx).await
        });

        let (r1, r2) = tokio::join!(h1, h2);
        let f1 = r1.unwrap();
        let f2 = r2.unwrap();

        // One should be blocked (superseded), one should continue with injected album.
        let mut continued = Vec::new();
        for f in [f1, f2] {
            match f {
                PluginFlow::Block => {}
                PluginFlow::Continue => continued.push(()),
            }
        }
        // Can't inspect ctx from spawned tasks; test via a fresh direct run below.
        assert_eq!(continued.len(), 1);
    }

    #[tokio::test]
    async fn injected_album_contains_messages() {
        let plugin = AlbumsPlugin::new().latency(Duration::from_millis(20));
        let bot = Bot::new("123:TEST");

        // First part in background (will be blocked when second arrives).
        let p = Arc::new(plugin);
        let p1 = p.clone();
        let b1 = bot.clone();
        let h1 = tokio::spawn(async move {
            let mut ctx =
                Context::for_dispatch(msg_update(1, "g2", 10, Some("cap")), b1, State::new());
            let flow = p1.before_update(&mut ctx).await;
            (flow, ctx.injected.contains_key(&TypeId::of::<Album>()))
        });

        // Give first part time to register.
        tokio::time::sleep(Duration::from_millis(5)).await;

        let mut ctx2 =
            Context::for_dispatch(msg_update(2, "g2", 11, None), bot.clone(), State::new());
        let flow2 = p.before_update(&mut ctx2).await;

        let (flow1, injected1) = h1.await.unwrap();
        assert!(matches!(flow1, PluginFlow::Block));
        assert!(!injected1);
        assert!(matches!(flow2, PluginFlow::Continue));

        let album = ctx2
            .injected
            .get(&TypeId::of::<Album>())
            .and_then(|v| v.downcast_ref::<Album>())
            .unwrap();
        assert_eq!(album.media_group_id(), "g2");
        assert_eq!(album.len(), 2);
        assert_eq!(album.caption(), Some("cap"));
        assert_eq!(album.messages()[0].message_id, 10);
        assert_eq!(album.messages()[1].message_id, 11);
        assert_eq!(album.photos().len(), 2);
        assert_eq!(album.media().len(), 2);
    }
}
