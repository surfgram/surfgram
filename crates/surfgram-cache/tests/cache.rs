use serde_json::json;
use surfgram_cache::{Cache, CachePlugin};
use surfgram_core::{Bot, Update};

fn msg_update(update_id: i64, chat_id: i64, message_id: i64, user_id: i64, text: &str) -> Update {
    serde_json::from_value(json!({
        "update_id": update_id,
        "message": {
            "message_id": message_id,
            "date": 1,
            "chat": {"id": chat_id, "type": "private"},
            "from": {"id": user_id, "is_bot": false, "first_name": "u"},
            "text": text
        }
    }))
    .unwrap()
}

#[test]
fn plugin_installs_cache() {
    let bot = Bot::new("123:TEST").plugin(CachePlugin::new().capacity(10));
    let cache = bot.extensions().get::<Cache>().unwrap();
    assert!(cache.message(1, 1).is_none());
    assert!(cache.callback_query("x").is_none());
    assert!(cache.user(1).is_none());
    assert!(cache.chat(1).is_none());
    assert!(!cache.seen_callback_query("x"));
}

#[tokio::test]
async fn records_message_user_and_chat() {
    let bot = Bot::new("123:TEST").plugin(CachePlugin::new().capacity(10));
    let cache = bot.extensions().get::<Cache>().unwrap();

    let handled = bot.handle_update(msg_update(1, 100, 5, 7, "m5")).await;
    assert!(handled);

    let cached = cache.message(100, 5).unwrap();
    assert_eq!(cached.text.as_deref(), Some("m5"));
    assert_eq!(cache.user(7).unwrap().id, 7);
    assert_eq!(cache.chat(100).unwrap().id, 100);
    assert_eq!(cache.message_count(), 1);
}

#[tokio::test]
async fn records_callback_query_and_message() {
    let bot = Bot::new("123:TEST").plugin(CachePlugin::new().capacity(10));
    let cache = bot.extensions().get::<Cache>().unwrap();

    let update: Update = serde_json::from_value(json!({
        "update_id": 2,
        "callback_query": {
            "id": "cb1",
            "from": {"id": 9, "is_bot": false, "first_name": "u"},
            "chat_instance": "ci",
            "message": {
                "message_id": 2,
                "date": 1,
                "chat": {"id": 100, "type": "private"},
                "from": {"id": 1, "is_bot": false, "first_name": "u"},
                "text": "hi"
            }
        }
    }))
    .unwrap();

    let handled = bot.handle_update(update).await;
    assert!(handled);

    assert!(cache.seen_callback_query("cb1"));
    assert_eq!(cache.callback_query("cb1").unwrap().from.id, 9);
    assert_eq!(cache.message(100, 2).unwrap().message_id, 2);
    assert_eq!(cache.user(9).unwrap().id, 9);
    assert_eq!(cache.user(1).unwrap().id, 1);
}

#[tokio::test]
async fn evicts_oldest_messages_by_capacity() {
    let bot = Bot::new("123:TEST").plugin(CachePlugin::new().capacity(2));
    let cache = bot.extensions().get::<Cache>().unwrap();

    for (upd, mid) in [(1, 10), (2, 11), (3, 12)] {
        assert!(bot.handle_update(msg_update(upd, 100, mid, 1, "x")).await);
    }

    assert!(cache.message(100, 10).is_none());
    assert!(cache.message(100, 11).is_some());
    assert!(cache.message(100, 12).is_some());
    assert_eq!(cache.message_count(), 2);
}

#[tokio::test]
async fn records_edited_and_channel_posts() {
    let bot = Bot::new("123:TEST").plugin(CachePlugin::new().capacity(10));
    let cache = bot.extensions().get::<Cache>().unwrap();

    let edited: Update = serde_json::from_value(json!({
        "update_id": 1,
        "edited_message": {
            "message_id": 1,
            "date": 1,
            "chat": {"id": 200, "type": "private"},
            "from": {"id": 2, "is_bot": false, "first_name": "u"},
            "text": "edited"
        }
    }))
    .unwrap();
    assert!(bot.handle_update(edited).await);

    let channel_post: Update = serde_json::from_value(json!({
        "update_id": 2,
        "channel_post": {
            "message_id": 7,
            "date": 1,
            "chat": {"id": 300, "type": "channel", "title": "c"},
            "text": "post"
        }
    }))
    .unwrap();
    assert!(bot.handle_update(channel_post).await);

    assert_eq!(cache.message(200, 1).unwrap().chat.id, 200);
    assert_eq!(cache.message(300, 7).unwrap().chat.id, 300);
    assert!(cache.chat(300).is_some());
}
