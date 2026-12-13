use surfgram::plugin::matches_pattern;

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
