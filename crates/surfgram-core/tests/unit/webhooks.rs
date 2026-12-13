use super::*;

#[test]
fn validates_webhook_secret() {
    assert!(secret_matches("s3cret", Some("s3cret")));
    assert!(!secret_matches("s3cret", Some("s3creT")));
    assert!(!secret_matches("s3cret", Some("s3cret ")));
    assert!(!secret_matches("s3cret", None));
}

#[test]
fn normalizes_webhook_paths() {
    assert_eq!(normalize_path("telegram".into()), "/telegram");
    assert_eq!(normalize_path("/telegram".into()), "/telegram");
}
