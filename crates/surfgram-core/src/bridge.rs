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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_entity_kinds() {
        let cases = [
            (EntityKind::Bold, InputMessageEntityType::Bold),
            (EntityKind::Italic, InputMessageEntityType::Italic),
            (EntityKind::Underline, InputMessageEntityType::Underline),
            (
                EntityKind::Strikethrough,
                InputMessageEntityType::Strikethrough,
            ),
            (EntityKind::Spoiler, InputMessageEntityType::Spoiler),
            (EntityKind::Blockquote, InputMessageEntityType::Blockquote),
            (
                EntityKind::ExpandableBlockquote,
                InputMessageEntityType::ExpandableBlockquote,
            ),
            (EntityKind::Code, InputMessageEntityType::Code),
            (
                EntityKind::Pre { language: None },
                InputMessageEntityType::Pre,
            ),
            (
                EntityKind::TextLink {
                    url: "https://e.com".into(),
                },
                InputMessageEntityType::TextLink,
            ),
            (
                EntityKind::CustomEmoji {
                    custom_emoji_id: "42".into(),
                },
                InputMessageEntityType::CustomEmoji,
            ),
            (
                EntityKind::DateTime {
                    unix_time: 1,
                    format: "dD".into(),
                },
                InputMessageEntityType::DateTime,
            ),
        ];

        for (kind, expected) in cases {
            let converted = InputMessageEntity::from(Entity {
                offset: 1,
                length: 2,
                kind,
            });
            assert_eq!(converted.offset, 1);
            assert_eq!(converted.length, 2);
            assert_eq!(converted.r#type, expected);
        }
    }

    #[test]
    fn keeps_entity_payloads() {
        let pre = InputMessageEntity::from(Entity {
            offset: 0,
            length: 4,
            kind: EntityKind::Pre {
                language: Some("rust".into()),
            },
        });
        assert_eq!(pre.language.as_deref(), Some("rust"));

        let link = InputMessageEntity::from(Entity {
            offset: 0,
            length: 4,
            kind: EntityKind::TextLink {
                url: "https://e.com".into(),
            },
        });
        assert_eq!(link.url.as_deref(), Some("https://e.com"));

        let emoji = InputMessageEntity::from(Entity {
            offset: 0,
            length: 2,
            kind: EntityKind::CustomEmoji {
                custom_emoji_id: "42".into(),
            },
        });
        assert_eq!(emoji.custom_emoji_id.as_deref(), Some("42"));

        let date = InputMessageEntity::from(Entity {
            offset: 0,
            length: 5,
            kind: EntityKind::DateTime {
                unix_time: 1_700_000_000,
                format: "dD".into(),
            },
        });
        assert_eq!(date.unix_time, Some(1_700_000_000));
        assert_eq!(date.date_time_format.as_deref(), Some("dD"));
    }

    #[test]
    fn converts_html_to_rich_message() {
        let html = Html::new().heading(1, "Hi & bye");

        let borrowed = InputRichMessage::from(&html);
        assert_eq!(borrowed.html.as_deref(), Some("<h1>Hi &amp; bye</h1>"));
        assert!(borrowed.markdown.is_none());
        assert!(borrowed.blocks.is_none());

        let owned = InputRichMessage::from(html);
        assert_eq!(owned.html.as_deref(), Some("<h1>Hi &amp; bye</h1>"));
    }
}
