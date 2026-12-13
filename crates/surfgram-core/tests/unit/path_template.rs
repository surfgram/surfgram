use super::*;

#[test]
fn matches_simple_templates() {
    let captures = match_template("/ban 42", "/ban {user_id}").unwrap();
    assert_eq!(captures, vec![("user_id".into(), "42".into())]);
}

#[test]
fn matches_multiple_parameters() {
    let captures = match_template("a:b:c", "{first}:{second}:{third}").unwrap();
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
    let captures = match_template("/ban 42 extra", "/ban {user_id}").unwrap();
    assert_eq!(captures, vec![("user_id".into(), "42 extra".into())]);
}

#[test]
fn rejects_mismatched_prefix() {
    assert!(match_template("/kick 42", "/ban {user_id}").is_none());
}
