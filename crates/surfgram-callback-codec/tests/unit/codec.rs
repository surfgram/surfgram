use super::*;

#[test]
fn text_codec_roundtrip() {
    let data = TextCodec.encode("product", 3, "0.3f").expect("encode");
    assert_eq!(data, "product.3.0.3f");
    assert_eq!(
        TextCodec.decode(&data).expect("decode"),
        Decoded {
            prefix: "product".into(),
            version: 3,
            body: "0.3f".into(),
        }
    );
}

#[test]
fn base64_fallback_roundtrip() {
    let text = "product.1.(0.3f)".to_owned();
    let wrapped = finish(text.clone()).expect("fallback");
    assert!(wrapped.starts_with(BASE64_MARKER));
    assert_eq!(unwrap(&wrapped).expect("unwrap"), text);
}

#[test]
fn too_long_is_reported() {
    let error = finish("x".repeat(65)).expect_err("too long");
    assert!(error.is_too_long());
    assert_eq!(
        error.to_string(),
        "callback data is 65 bytes, but Telegram allows at most 64"
    );
}
