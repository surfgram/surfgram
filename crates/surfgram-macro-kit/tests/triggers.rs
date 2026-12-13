use surfgram_macro_kit::{trigger, trigger_for_payload, TRIGGERS};

#[test]
fn triggers_table_has_message() {
    let t = trigger("message").expect("message trigger");
    assert_eq!(t.field, "message");
    assert!(!t.payloads.is_empty());
}

#[test]
fn trigger_for_payload_resolves_message() {
    let t = trigger_for_payload("Message").expect("message payload");
    assert_eq!(t.field, "message");
}

#[test]
fn triggers_are_non_empty() {
    assert!(!TRIGGERS.is_empty());
    assert!(TRIGGERS.iter().any(|t| t.field == "callback_query"));
}
