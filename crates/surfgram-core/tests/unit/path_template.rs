use super::*;

#[test]
fn matches_simple_templates() {
    let captures = match_template("/ban 42", "/ban {user_id}", None).unwrap();
    assert_eq!(captures, vec![("user_id".into(), "42".into())]);
}

#[test]
fn matches_multiple_parameters() {
    let captures = match_template("a:b:c", "{first}:{second}:{third}", None).unwrap();
    assert_eq!(
        captures,
        vec![
            ("first".into(), "a".into()),
            ("second".into(), "b".into()),
            ("third".into(), "c".into()),
        ]
    );
}

#[test]
fn captures_remaining_text() {
    let captures = match_template("/ban 42 extra", "/ban {user_id}", None).unwrap();
    assert_eq!(captures, vec![("user_id".into(), "42 extra".into())]);
}

#[test]
fn rejects_mismatched_prefix() {
    assert!(match_template("/kick 42", "/ban {user_id}", None).is_none());
}

#[test]
fn respects_bot_username_in_command_templates() {
    let captures = match_template("/ban@mybot 42", "/ban {user_id}", Some("mybot")).unwrap();
    assert_eq!(captures, vec![("user_id".into(), "42".into())]);
    assert!(match_template("/ban@otherbot 42", "/ban {user_id}", Some("mybot")).is_none());
    // Unknown configured username keeps backward-compatible behavior.
    assert!(match_template("/ban@otherbot 42", "/ban {user_id}", None).is_some());
}
