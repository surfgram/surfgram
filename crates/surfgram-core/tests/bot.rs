use std::time::Duration;
use surfgram::Bot;

#[test]
fn bot_runtime_config_builders() {
    let bot = Bot::new("token")
        .max_concurrent_updates(10)
        .max_concurrent_handlers(20)
        .shutdown_timeout(Duration::from_secs(3));
    let cfg = bot.runtime_config();
    assert_eq!(cfg.max_concurrent_updates, Some(10));
    assert_eq!(cfg.max_concurrent_handlers, Some(20));
    assert_eq!(cfg.shutdown_timeout, Duration::from_secs(3));

    let bot = Bot::new("token").unbounded_updates().unbounded_handlers();
    let cfg = bot.runtime_config();
    assert_eq!(cfg.max_concurrent_updates, None);
    assert_eq!(cfg.max_concurrent_handlers, None);
}
