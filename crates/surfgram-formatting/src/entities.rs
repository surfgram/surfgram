//! Fluent builder for message entities.
//!
//! Entities describe formatting for ranges of a plain text instead of
//! embedding markup in it, so there is nothing to escape: whatever the user
//! wrote is sent verbatim. This is the safest way to format untrusted text.
//!
//! ```
//! use surfgram_formatting::prelude::*;
//!
//! let message = Entities::new()
//!     .text("Hello, ")
//!     .bold("world")
//!     .text("!");
//!
//! assert_eq!(message.as_text(), "Hello, world!");
//!
//! let bold = &message.as_entities()[0];
//! assert_eq!(bold.kind, EntityKind::Bold);
//! assert_eq!((bold.offset, bold.length), (7, 5));
//! ```
//!
//! Offsets and lengths are measured in [UTF-16 code units], exactly as the Bot
//! API expects, so non-ASCII text and emoji are handled correctly.
//!
//! Use [`Entities::into_parts`] to turn the builder into the two values a Bot
//! API method takes:
//!
//! ```ignore
//! let (text, entities) = Entities::new().text("Hi ").bold("Tom").into_parts::<InputMessageEntity>();
//! api.send_message(chat_id, text).entities(entities);
//! ```
//!
//! [UTF-16 code units]: https://core.telegram.org/api/entities#entity-length

use std::fmt;

/// The formatting applied to an [`Entity`] range.
///
/// Only formatting entities are represented here; entities that Telegram
/// detects automatically (mentions, hashtags, URLs, …) are not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntityKind {
    /// Bold text.
    Bold,
    /// Italic text.
    Italic,
    /// Underlined text.
    Underline,
    /// Strikethrough text.
    Strikethrough,
    /// Hidden until tapped.
    Spoiler,
    /// Block quotation.
    Blockquote,
    /// Collapsed-by-default block quotation.
    ExpandableBlockquote,
    /// Monowidth inline text.
    Code,
    /// Monowidth block, optionally with a language hint.
    Pre { language: Option<String> },
    /// Clickable text.
    TextLink { url: String },
    /// An inline custom emoji.
    CustomEmoji { custom_emoji_id: String },
    /// A formatted date and time.
    DateTime { unix_time: i32, format: String },
}

/// One formatting span of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entity {
    /// Start of the span in UTF-16 code units.
    pub offset: i32,
    /// Length of the span in UTF-16 code units.
    pub length: i32,
    /// Formatting applied to the span.
    pub kind: EntityKind,
}

/// A plain text with fluent entity formatting.
///
/// All methods consume and return the builder. Read the result with
/// [`as_text`](Self::as_text) / [`as_entities`](Self::as_entities), or convert
/// it with [`into_parts`](Self::into_parts).
#[must_use = "call `.as_text()`, `.as_entities()` or `.into_parts()` to read the result"]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entities {
    text: String,
    utf16_len: usize,
    entities: Vec<Entity>,
}

impl Entities {
    /// Creates an empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a builder with room for `capacity` bytes of text.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            text: String::with_capacity(capacity),
            utf16_len: 0,
            entities: Vec::new(),
        }
    }

    /// Appends plain text.
    pub fn text(mut self, text: impl AsRef<str>) -> Self {
        self.push_plain(text.as_ref());
        self
    }

    /// Appends a newline.
    pub fn line(mut self) -> Self {
        self.push_plain("\n");
        self
    }

    /// Appends bold text.
    pub fn bold(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Bold)
    }

    /// Appends italic text.
    pub fn italic(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Italic)
    }

    /// Appends underlined text.
    pub fn underline(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Underline)
    }

    /// Appends strikethrough text.
    pub fn strikethrough(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Strikethrough)
    }

    /// Appends spoiler text.
    pub fn spoiler(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Spoiler)
    }

    /// Appends inline code.
    pub fn code(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Code)
    }

    /// Appends a code block without a language hint.
    pub fn pre(self, code: impl AsRef<str>) -> Self {
        self.formatted(code.as_ref(), EntityKind::Pre { language: None })
    }

    /// Appends a code block with a language hint.
    pub fn pre_language(self, language: impl Into<String>, code: impl AsRef<str>) -> Self {
        self.formatted(
            code.as_ref(),
            EntityKind::Pre {
                language: Some(language.into()),
            },
        )
    }

    /// Appends a block quotation.
    pub fn blockquote(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Blockquote)
    }

    /// Appends an expandable block quotation.
    pub fn expandable_blockquote(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::ExpandableBlockquote)
    }

    /// Appends clickable text.
    pub fn link(self, text: impl AsRef<str>, url: impl Into<String>) -> Self {
        self.formatted(text.as_ref(), EntityKind::TextLink { url: url.into() })
    }

    /// Appends a custom emoji; `fallback` is shown by clients without support.
    pub fn custom_emoji(self, emoji_id: impl Into<String>, fallback: impl AsRef<str>) -> Self {
        self.formatted(
            fallback.as_ref(),
            EntityKind::CustomEmoji {
                custom_emoji_id: emoji_id.into(),
            },
        )
    }

    /// Appends a formatted date and time.
    ///
    /// `format` follows Telegram's [date-time entity formatting] rules.
    ///
    /// [date-time entity formatting]: https://core.telegram.org/bots/api#date-time-entity-formatting
    pub fn date_time(
        self,
        text: impl AsRef<str>,
        unix_time: i32,
        format: impl Into<String>,
    ) -> Self {
        self.formatted(
            text.as_ref(),
            EntityKind::DateTime {
                unix_time,
                format: format.into(),
            },
        )
    }

    /// Appends `text` formatted with an arbitrary [`EntityKind`].
    pub fn formatted(mut self, text: impl AsRef<str>, kind: EntityKind) -> Self {
        let text = text.as_ref();
        let offset = self.utf16_len as i32;
        self.push_plain(text);

        let length = text.encode_utf16().count() as i32;
        if length > 0 {
            self.entities.push(Entity {
                offset,
                length,
                kind,
            });
        }
        self
    }

    /// Returns the assembled text.
    pub fn as_text(&self) -> &str {
        &self.text
    }

    /// Returns the assembled entities.
    pub fn as_entities(&self) -> &[Entity] {
        &self.entities
    }

    /// Returns `true` if neither text nor entities were added.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Returns the length of the text in bytes.
    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// Consumes the builder and returns its text and API entities.
    ///
    /// `T` is inferred from the call site; surfgram implements
    /// `From<Entity>` for `InputMessageEntity`, so in a bot this is simply:
    ///
    /// ```ignore
    /// let (text, entities) = Entities::new().bold("Hi").into_parts::<InputMessageEntity>();
    /// ```
    pub fn into_parts<T: From<Entity>>(self) -> (String, Vec<T>) {
        let entities = self.entities.into_iter().map(T::from).collect();
        (self.text, entities)
    }

    /// Consumes the builder and returns its text.
    pub fn into_text(self) -> String {
        self.text
    }

    fn push_plain(&mut self, text: &str) {
        self.text.push_str(text);
        self.utf16_len += text.encode_utf16().count();
    }
}

impl fmt::Display for Entities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl AsRef<str> for Entities {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

impl From<Entities> for String {
    fn from(entities: Entities) -> Self {
        entities.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_offsets() {
        let message = Entities::new()
            .text("Hello, ")
            .bold("world")
            .text("!")
            .link(" docs", "https://example.com");

        assert_eq!(message.as_text(), "Hello, world! docs");
        assert_eq!(
            message.as_entities(),
            &[
                Entity {
                    offset: 7,
                    length: 5,
                    kind: EntityKind::Bold,
                },
                Entity {
                    offset: 13,
                    length: 5,
                    kind: EntityKind::TextLink {
                        url: "https://example.com".into(),
                    },
                },
            ]
        );
    }

    #[test]
    fn counts_utf16_code_units() {
        let message = Entities::new().text("🙂 ").bold("дом");

        assert_eq!(message.as_text(), "🙂 дом");
        assert_eq!(
            message.as_entities(),
            &[Entity {
                offset: 3,
                length: 3,
                kind: EntityKind::Bold,
            }]
        );
    }

    #[test]
    fn skips_empty_entities() {
        let message = Entities::new().bold("").text("x");
        assert!(message.as_entities().is_empty());
        assert_eq!(message.as_text(), "x");
    }

    #[test]
    fn ignores_empty_entity_kind_payloads() {
        let message = Entities::new()
            .pre_language("rust", "fn main() {}")
            .custom_emoji("5368324170671202286", "🙂")
            .date_time("today", 1_700_000_000, "dD");

        assert_eq!(message.as_entities().len(), 3);
        assert_eq!(
            message.as_entities()[1].kind,
            EntityKind::CustomEmoji {
                custom_emoji_id: "5368324170671202286".into(),
            }
        );
    }

    #[test]
    fn converts_to_api_entities() {
        struct InputEntity(Entity);

        impl From<Entity> for InputEntity {
            fn from(entity: Entity) -> Self {
                Self(entity)
            }
        }

        let (text, entities) = Entities::new()
            .text("Hi ")
            .bold("Tom")
            .into_parts::<InputEntity>();

        assert_eq!(text, "Hi Tom");
        assert_eq!(entities.len(), 1);
        assert_eq!(entities[0].0.offset, 3);
        assert_eq!(entities[0].0.length, 3);
    }
}
