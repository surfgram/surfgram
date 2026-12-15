//! Conversions from [`surfgram_formatting`] values to generated Bot API types.
//!
//! The formatting crate is independent from the generated API, so the bridge
//! lives here: it is compiled only once, together with the types it converts
//! to.

use crate::types::{InputMessageEntity, InputMessageEntityType, InputRichMessage};
use surfgram_formatting::entities::{Entity, EntityKind};
use surfgram_formatting::html::Html;

/// Builds a rich message from [`Html`].
///
/// This makes `send_rich_message` accept the HTML builder directly:
///
/// ```
/// use surfgram::prelude::*;
///
/// let rich = InputRichMessage::from(Html::new().heading(1, "Hello"));
/// assert_eq!(rich.html.as_deref(), Some("<h1>Hello</h1>"));
/// ```
impl From<Html> for InputRichMessage {
    fn from(html: Html) -> Self {
        InputRichMessage::new().html(html.build())
    }
}

impl From<&Html> for InputRichMessage {
    fn from(html: &Html) -> Self {
        InputRichMessage::new().html(html.as_str().to_owned())
    }
}

impl From<Entity> for InputMessageEntity {
    fn from(entity: Entity) -> Self {
        let Entity {
            offset,
            length,
            kind,
        } = entity;

        let mut converted = InputMessageEntity {
            custom_emoji_id: None,
            date_time_format: None,
            language: None,
            length,
            offset,
            r#type: InputMessageEntityType::Bold,
            unix_time: None,
            url: None,
            user: None,
        };

        converted.r#type = match kind {
            EntityKind::Mention => InputMessageEntityType::Mention,
            EntityKind::Hashtag => InputMessageEntityType::Hashtag,
            EntityKind::Cashtag => InputMessageEntityType::Cashtag,
            EntityKind::BotCommand => InputMessageEntityType::BotCommand,
            EntityKind::Url => InputMessageEntityType::Url,
            EntityKind::Email => InputMessageEntityType::Email,
            EntityKind::PhoneNumber => InputMessageEntityType::PhoneNumber,
            EntityKind::BankCardNumber => InputMessageEntityType::BankCardNumber,
            EntityKind::TonAddress => InputMessageEntityType::TonAddress,
            EntityKind::Bold => InputMessageEntityType::Bold,
            EntityKind::Italic => InputMessageEntityType::Italic,
            EntityKind::Underline => InputMessageEntityType::Underline,
            EntityKind::Strikethrough => InputMessageEntityType::Strikethrough,
            EntityKind::Spoiler => InputMessageEntityType::Spoiler,
            EntityKind::Blockquote => InputMessageEntityType::Blockquote,
            EntityKind::ExpandableBlockquote => InputMessageEntityType::ExpandableBlockquote,
            EntityKind::Code => InputMessageEntityType::Code,
            EntityKind::Pre { language } => {
                converted.language = language;
                InputMessageEntityType::Pre
            }
            EntityKind::TextLink { url } => {
                converted.url = Some(url);
                InputMessageEntityType::TextLink
            }
            EntityKind::TextMention { user_id } => {
                let user = crate::types::User {
                    id: user_id,
                    ..Default::default()
                };
                converted.user = Some(Box::new(user));
                InputMessageEntityType::TextMention
            }
            EntityKind::CustomEmoji { custom_emoji_id } => {
                converted.custom_emoji_id = Some(custom_emoji_id);
                InputMessageEntityType::CustomEmoji
            }
            EntityKind::DateTime { unix_time, format } => {
                converted.unix_time = Some(unix_time);
                converted.date_time_format = Some(format);
                InputMessageEntityType::DateTime
            }
        };

        converted
    }
}
