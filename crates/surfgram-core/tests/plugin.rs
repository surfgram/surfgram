use surfgram::plugin::{matches_pattern, matches_pattern_with_bot};

#[test]
fn matches_pattern_cases() {
    assert!(matches_pattern(Some("/start"), "/start"));
    assert!(matches_pattern(Some("/start@mybot payload"), "/start"));
    assert!(!matches_pattern(Some("/starting"), "/start"));
    assert!(matches_pattern(Some("hello world"), "hel*"));
    assert!(!matches_pattern(Some("hello"), "bye*"));
    assert!(matches_pattern(Some("exact"), "exact"));
    assert!(!matches_pattern(None, "/start"));
}

#[test]
fn matches_pattern_respects_bot_username() {
    assert!(matches_pattern_with_bot(
        Some("/start"),
        "/start",
        Some("mybot")
    ));
    assert!(matches_pattern_with_bot(
        Some("/start@mybot"),
        "/start",
        Some("mybot")
    ));
    assert!(matches_pattern_with_bot(
        Some("/start@MyBot payload"),
        "/start",
        Some("mybot")
    ));
    assert!(!matches_pattern_with_bot(
        Some("/start@otherbot payload"),
        "/start",
        Some("mybot")
    ));
    // Unknown bot username keeps backward-compatible behavior.
    assert!(matches_pattern_with_bot(
        Some("/start@otherbot payload"),
        "/start",
        None
    ));
    // Wildcard command patterns must also respect bot username.
    assert!(matches_pattern_with_bot(
        Some("/start@mybot payload"),
        "/start*",
        Some("mybot")
    ));
    assert!(!matches_pattern_with_bot(
        Some("/start@otherbot payload"),
        "/start*",
        Some("mybot")
    ));
}
