use std::fmt;

/// The formatting or semantic meaning applied to an [`Entity`] range.
///
/// Covers the full set of Telegram Bot API message entity types, including
/// auto-detected entities (mentions, URLs, hashtags, �?�) so they can be
/// emitted explicitly when needed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntityKind {
    /// An `@username` mention.
    Mention,
    /// A `#hashtag`.
    Hashtag,
    /// A `$USD` cashtag.
    Cashtag,
    /// A `/start@bot` bot command.
    BotCommand,
    /// A URL.
    Url,
    /// An email address.
    Email,
    /// A phone number.
    PhoneNumber,
    /// A bank card number.
    BankCardNumber,
    /// A TON address.
    TonAddress,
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
    /// A mention of a user without a username (by user id).
    TextMention { user_id: i64 },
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

    /// Appends an `@username` mention entity.
    pub fn mention(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Mention)
    }

    /// Appends a `#hashtag` entity.
    pub fn hashtag(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Hashtag)
    }

    /// Appends a `$USD` cashtag entity.
    pub fn cashtag(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Cashtag)
    }

    /// Appends a bot command entity (e.g. `/start@bot`).
    pub fn bot_command(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::BotCommand)
    }

    /// Appends a URL entity.
    pub fn url(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Url)
    }

    /// Appends an email address entity.
    pub fn email(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::Email)
    }

    /// Appends a phone number entity.
    pub fn phone_number(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::PhoneNumber)
    }

    /// Appends a bank card number entity.
    pub fn bank_card_number(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::BankCardNumber)
    }

    /// Appends a TON address entity.
    pub fn ton_address(self, text: impl AsRef<str>) -> Self {
        self.formatted(text.as_ref(), EntityKind::TonAddress)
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

    /// Appends a text mention for a user without a username.
    pub fn text_mention(self, text: impl AsRef<str>, user_id: i64) -> Self {
        self.formatted(text.as_ref(), EntityKind::TextMention { user_id })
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

    /// Adds a raw entity span without appending text.
    ///
    /// This enables overlapping/nested entities (for example bold + italic over
    /// the same range, or a link inside a blockquote) when the flat builder
    /// methods are not enough.
    pub fn span(self, offset: i32, length: i32, kind: EntityKind) -> Self {
        self.try_span(offset, length, kind).unwrap_or_else(|e| e)
    }

    /// Adds a raw entity span with bounds validation.
    ///
    /// Returns `Err(self)` when the range is invalid.
    pub fn try_span(mut self, offset: i32, length: i32, kind: EntityKind) -> Result<Self, Self> {
        let end = offset.checked_add(length);
        let valid =
            length > 0 && offset >= 0 && end.is_some_and(|end| end <= self.utf16_len as i32);
        if !valid {
            return Err(self);
        }
        self.entities.push(Entity {
            offset,
            length,
            kind,
        });
        Ok(self)
    }

    /// Merges another built [`Entities`] value into this builder.
    ///
    /// Entity offsets are shifted by the current text length (UTF-16).
    pub fn push(mut self, other: Entities) -> Self {
        let shift = self.utf16_len as i32;
        self.text.push_str(&other.text);
        self.utf16_len += other.utf16_len;
        self.entities
            .extend(other.entities.into_iter().map(|mut e| {
                e.offset += shift;
                e
            }));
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
