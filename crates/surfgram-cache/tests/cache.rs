use surfgram_cache::{Cache, CachePlugin};
use surfgram_core::Bot;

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
