use surfgram_callback_codec::{
    CallbackCodec, CallbackData, CallbackError, Decoded, HmacSha256, SignedCallbackData, TextCodec,
};

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "product", version = 1)]
enum ProductCallback {
    Open { id: u64 },
    Delete { id: u64 },
    Page { page: u32 },
    Pair(u64, String),
    Unit,
}

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "page", version = 1)]
struct Pagination {
    page: u16,
    category: Option<u16>,
}

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "inner", version = 1)]
struct Inner {
    id: u64,
}

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "outer", version = 1)]
struct Outer {
    inner: Inner,
}

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "all", version = 2)]
struct All {
    signed: i64,
    big: i128,
    flag: bool,
    character: char,
    text: String,
    maybe: Option<u16>,
}

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "p", version = 1)]
struct Ping {
    id: u64,
}

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "empty", version = 1)]
struct Empty {}

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "blank", version = 1)]
struct Blank {
    value: String,
}

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "small", version = 1)]
struct Small {
    value: u8,
}

#[test]
fn enum_roundtrip() {
    let values = [
        ProductCallback::Open { id: 123 },
        ProductCallback::Delete { id: 7 },
        ProductCallback::Page { page: 42 },
        ProductCallback::Pair(9, "a.b".into()),
        ProductCallback::Unit,
    ];
    for value in values {
        let data = value.encode().expect("encode");
        assert!(
            data.len() <= 64,
            "`{data}` is too long for a callback in this test"
        );
        assert_eq!(ProductCallback::decode(&data).expect("decode"), value);
    }
}

#[test]
fn compact_wire_format_is_human_readable() {
    assert_eq!(
        ProductCallback::Open { id: 123 }.encode().unwrap(),
        "product.1.0.3f"
    );
    assert_eq!(
        ProductCallback::Page { page: 42 }.encode().unwrap(),
        "product.1.2.16"
    );
    assert_eq!(ProductCallback::Unit.encode().unwrap(), "product.1.4");
}

#[test]
fn struct_with_option_roundtrip() {
    let value = Pagination {
        page: 3,
        category: Some(12),
    };
    let data = value.encode().expect("encode");
    assert_eq!(data, "page.1.3.-c");
    assert_eq!(Pagination::decode(&data).expect("decode"), value);

    let value = Pagination {
        page: 3,
        category: None,
    };
    let data = value.encode().expect("encode");
    assert_eq!(data, "page.1.3.~");
    assert_eq!(Pagination::decode(&data).expect("decode"), value);
}

#[test]
fn nested_values_use_base64url() {
    let value = Outer {
        inner: Inner { id: 5 },
    };
    let data = value.encode().expect("encode");
    assert!(data.starts_with("~b64~"), "unexpected encoding: {data}");
    assert_eq!(Outer::decode(&data).expect("decode"), value);
}

#[test]
fn all_supported_field_types_roundtrip() {
    let value = All {
        signed: -123,
        big: -1,
        flag: true,
        character: 'я',
        text: "hi".into(),
        maybe: Some(65535),
    };
    let data = value.encode().expect("encode");
    assert_eq!(All::decode(&data).expect("decode"), value);
}

#[test]
fn empty_struct_roundtrip() {
    let data = Empty {}.encode().expect("encode");
    assert_eq!(data, "empty.1.");

    let value = Empty::decode(&data).expect("decode");
    assert_eq!(value, Empty {});
}

#[test]
fn empty_string_is_not_a_missing_field() {
    let value = Blank {
        value: String::new(),
    };
    let data = value.encode().expect("encode");
    assert_eq!(data, "blank.1.");
    assert_eq!(Blank::decode(&data).expect("decode"), value);
}

#[test]
fn out_of_range_integers_are_invalid_fields() {
    let error = Small::decode("small.1.100").expect_err("does not fit in u8");
    assert!(matches!(
        error,
        CallbackError::InvalidField {
            index: 1,
            kind: "integer",
            ..
        }
    ));
    assert!(error.to_string().contains("out of range"));
}

#[test]
fn errors_are_explicit() {
    let error = ProductCallback::decode("other.1.0.3f").expect_err("wrong prefix");
    assert!(matches!(
        error,
        CallbackError::Prefix {
            expected: "product",
            ..
        }
    ));

    let error = ProductCallback::decode("product.2.0.3f").expect_err("wrong version");
    assert!(matches!(
        error,
        CallbackError::Version {
            expected: 1,
            found: 2
        }
    ));

    let error = ProductCallback::decode("product.1.2r").expect_err("unknown variant");
    assert!(matches!(
        error,
        CallbackError::UnknownVariant { index: 99, .. }
    ));

    let error = ProductCallback::decode("product").expect_err("malformed");
    assert!(matches!(error, CallbackError::Malformed { .. }));

    let error = ProductCallback::decode("product.1.0.3f.extra").expect_err("trailing");
    assert!(matches!(error, CallbackError::Trailing { .. }));

    let error = ProductCallback::decode("product.1.0.not-a-number").expect_err("bad field");
    assert!(matches!(error, CallbackError::InvalidField { .. }));
}

#[test]
fn too_long_is_rejected() {
    #[derive(CallbackData, Debug, PartialEq)]
    #[callback(prefix = "long", version = 1)]
    struct Long {
        text: String,
    }

    let error = Long {
        text: "x".repeat(80),
    }
    .encode()
    .expect_err("too long");
    assert!(error.is_too_long());
    assert!(error.to_string().contains("at most 64"));
}

struct CustomCodec;

impl CallbackCodec for CustomCodec {
    fn encode(&self, prefix: &str, version: u8, body: &str) -> Result<String, CallbackError> {
        Ok(format!("custom:{prefix}|{version}|{body}"))
    }

    fn decode(&self, data: &str) -> Result<Decoded, CallbackError> {
        let rest = data
            .strip_prefix("custom:")
            .ok_or_else(|| CallbackError::trailing(data))?;
        let mut parts = rest.splitn(3, '|');
        let prefix = parts.next().unwrap_or_default().to_owned();
        let version = parts
            .next()
            .and_then(|version| version.parse().ok())
            .unwrap_or_default();
        let body = parts.next().unwrap_or_default().to_owned();
        Ok(Decoded {
            prefix,
            version,
            body,
        })
    }
}

#[test]
fn custom_codec_roundtrip() {
    let value = Pagination {
        page: 1,
        category: None,
    };
    let data = value.encode_with(&CustomCodec).expect("encode");
    assert_eq!(
        Pagination::decode_with(&data, &CustomCodec).expect("decode"),
        value
    );

    // `finish` still applies the URL-safe wrapper around the custom output.
    let error = TextCodec.decode(&data).expect_err("not the text codec");
    assert!(matches!(error, CallbackError::Malformed { .. }));
}

#[test]
fn signed_roundtrip_and_tampering() {
    let signer = HmacSha256::new("secret");
    let value = Ping { id: 7 };
    let data = value.encode_signed(&signer).expect("fits");
    assert_eq!(Ping::decode_signed(&data, &signer).expect("decode"), value);

    let (payload, signature) = data.split_once(".sig.").expect("signed marker");
    let mut payload = payload.to_owned();
    payload.pop();
    payload.push('8');
    let tampered = format!("{payload}.sig.{signature}");
    let error = Ping::decode_signed(&tampered, &signer).expect_err("tampered");
    assert_eq!(error, CallbackError::BadSignature);
}
