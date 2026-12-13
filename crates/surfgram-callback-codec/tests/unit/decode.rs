use super::*;

#[test]
fn base36_roundtrip() {
    for value in [0u128, 1, 35, 36, 123, u64::MAX as u128, u128::MAX] {
        let text = crate::encode::encode_base36(value);
        assert_eq!(parse_base36(&text), Some(value), "value {value}");
    }
}

#[test]
fn signed_integers_roundtrip() {
    for value in [0i128, 1, -1, 123, -123, i64::MIN as i128, i64::MAX as i128] {
        let encoder = {
            let mut encoder = crate::Encoder::new();
            encoder.i128(value);
            encoder.finish()
        };
        let mut decoder = Decoder::new(&encoder);
        assert_eq!(decoder.i128().expect("decode"), value);
    }
}

#[test]
fn strings_roundtrip() {
    for value in ["", "hello", "a.b", "Привет", "%"] {
        let encoded = {
            let mut encoder = crate::Encoder::new();
            encoder.string(value);
            encoder.finish()
        };
        let mut decoder = Decoder::new(&encoded);
        assert_eq!(decoder.string().expect("decode"), value, "value {value}");
    }
}

#[test]
fn missing_and_trailing_are_reported() {
    let mut decoder = Decoder::new("");
    assert!(decoder.string().expect("first empty string").is_empty());
    let error = decoder.string().expect_err("missing");
    assert!(matches!(error, CallbackError::MissingField { .. }));

    let mut decoder = Decoder::new("a.b");
    assert_eq!(decoder.string().expect("first"), "a");
    assert!(!decoder.is_empty());
    assert_eq!(decoder.remaining(), "b");
}
