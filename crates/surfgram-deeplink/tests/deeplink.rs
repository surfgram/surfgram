use surfgram_deeplink::{start_param, validate_param, DeepLink, DeepLinkError};

#[test]
fn builds_start_link() {
    let link = DeepLink::bot("mybot").start("ref_42").unwrap();
    assert_eq!(link, "https://t.me/mybot?start=ref_42");
}

#[test]
fn strips_at_prefix() {
    let link = DeepLink::bot("@mybot").start("abc").unwrap();
    assert_eq!(link, "https://t.me/mybot?start=abc");
}

#[test]
fn builds_group_and_app_links() {
    let bot = DeepLink::bot("mybot");
    assert_eq!(
        bot.start_group("camp").unwrap(),
        "https://t.me/mybot?startgroup=camp"
    );
    assert_eq!(
        bot.start_group_admin("manage_chat+invite_users").unwrap(),
        "https://t.me/mybot?startgroup&admin=manage_chat+invite_users"
    );
    assert_eq!(
        bot.start_group_admin("").unwrap(),
        "https://t.me/mybot?startgroup"
    );
    assert_eq!(
        bot.start_app("open").unwrap(),
        "https://t.me/mybot?startapp=open"
    );
    assert_eq!(
        bot.start_app_link("game", "lvl_1").unwrap(),
        "https://t.me/mybot/game?startapp=lvl_1"
    );
}

#[test]
fn validates_param() {
    assert!(validate_param("ok_123-ABC").is_ok());
    assert_eq!(validate_param(""), Err(DeepLinkError::Empty));
    assert_eq!(validate_param(&"a".repeat(65)), Err(DeepLinkError::TooLong));
    assert_eq!(
        validate_param("bad space"),
        Err(DeepLinkError::InvalidCharacter(' '))
    );
}

#[test]
fn extracts_start_param() {
    assert_eq!(start_param("/start ref_42"), Some("ref_42"));
    assert_eq!(start_param("/start@mybot ref_42"), Some("ref_42"));
    assert_eq!(start_param("/start"), None);
    assert_eq!(start_param("/start@mybot"), None);
    assert_eq!(start_param("  /start   ref_42  "), Some("ref_42"));
    assert_eq!(start_param("/help ref_42"), None);
    assert_eq!(start_param("hello"), None);
}
