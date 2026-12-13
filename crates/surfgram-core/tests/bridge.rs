use surfgram::types::{InputMessageEntity, InputMessageEntityType, InputRichMessage};
use surfgram::formatting::html::Html;
use surfgram::formatting::entities::{Entity, EntityKind};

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
