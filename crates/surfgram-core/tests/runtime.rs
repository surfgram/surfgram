use std::time::Duration;
use surfgram::{Error, RuntimeConfig};

#[test]
fn runtime_config_defaults() {
    let cfg = RuntimeConfig::default();
    assert_eq!(cfg.max_concurrent_updates, Some(64));
    assert_eq!(cfg.max_concurrent_handlers, Some(256));
    assert_eq!(cfg.shutdown_timeout, Duration::from_secs(10));
}

#[test]
fn error_retryable_rules() {
    assert!(Error::Network("boom".into()).is_retryable());
    assert!(!Error::Transport("boom".into()).is_retryable());
    assert!(!Error::NoTransport.is_retryable());
    assert!(Error::Http {
        status: 429,
        body: String::new(),
        retry_after: Some(Duration::from_secs(1))
    }
    .is_retryable());
    assert!(Error::Http {
        status: 503,
        body: String::new(),
        retry_after: None
    }
    .is_retryable());
    assert!(!Error::Http {
        status: 400,
        body: String::new(),
        retry_after: None
    }
    .is_retryable());
}

#[test]
fn error_retry_after() {
    let err = Error::Http {
        status: 429,
        body: String::new(),
        retry_after: Some(Duration::from_secs(2)),
    };
    assert_eq!(err.retry_after(), Some(Duration::from_secs(2)));
    assert_eq!(Error::Network("x".into()).retry_after(), None);
}
