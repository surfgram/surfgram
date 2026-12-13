use surfgram_formatting::entities::{Entities, Entity, EntityKind};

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
    let message = Entities::new().text("\u{1F642} ").bold("a\u{1F44D}");

    assert_eq!(message.as_text(), "\u{1F642} a\u{1F44D}");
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
        .custom_emoji("5368324170671202286", "\u{1F44D}")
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
