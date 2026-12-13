//! The outer callback envelope and the default text codec.

use crate::error::CallbackError;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;

/// Telegram's hard limit for `callback_data`, in bytes.
pub const MAX_CALLBACK_DATA_BYTES: usize = 64;

/// Marks a payload whose text form was not URL-safe.
///
/// `~` cannot appear in a callback prefix (the derive rejects it), so this
/// marker cannot be confused with a normal `<prefix>.<version>.` envelope.
pub(crate) const BASE64_MARKER: &str = "~b64~";

/// A decoded outer envelope, before the prefix and version are checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// The prefix that was stored in the payload.
    pub prefix: String,
    /// The format version that was stored in the payload.
    pub version: u8,
    /// The encoded fields, ready for the derived decoder.
    pub body: String,
}

/// Turns a callback value into the exact string stored in `callback_data`.
///
/// The default implementation is [`TextCodec`]. Implement this trait to encrypt,
/// compress or otherwise wrap the payload.
pub trait CallbackCodec {
    /// Builds the outer representation from the prefix, version and field body.
    fn encode(&self, prefix: &str, version: u8, body: &str) -> Result<String, CallbackError>;

    /// Splits the outer representation back into its parts.
    fn decode(&self, data: &str) -> Result<Decoded, CallbackError>;
}

/// The default, human-readable codec: `<prefix>.<version>.<body>`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextCodec;

impl CallbackCodec for TextCodec {
    fn encode(&self, prefix: &str, version: u8, body: &str) -> Result<String, CallbackError> {
        if prefix.is_empty() {
            return Err(CallbackError::malformed("callback prefix is empty"));
        }
        Ok(format!("{prefix}.{version}.{body}"))
    }

    fn decode(&self, data: &str) -> Result<Decoded, CallbackError> {
        let mut parts = data.splitn(3, '.');
        let prefix = parts
            .next()
            .filter(|prefix| !prefix.is_empty())
            .ok_or_else(|| CallbackError::malformed("missing callback prefix"))?;
        let version = parts
            .next()
            .ok_or_else(|| CallbackError::malformed("missing callback version"))?;
        let body = parts
            .next()
            .ok_or_else(|| CallbackError::malformed("missing callback body"))?;
        let version = version.parse::<u8>().map_err(|_| {
            CallbackError::malformed(format!("invalid callback version `{version}`"))
        })?;
        Ok(Decoded {
            prefix: prefix.to_owned(),
            version,
            body: body.to_owned(),
        })
    }
}

/// Applies the base64url fallback and checks the 64-byte limit.
pub(crate) fn finish(data: String) -> Result<String, CallbackError> {
    let data = if is_url_safe(&data) {
        data
    } else {
        let encoded = URL_SAFE_NO_PAD.encode(data.as_bytes());
        format!("{BASE64_MARKER}{encoded}")
    };
    check_len(&data)?;
    Ok(data)
}

/// Undoes the base64url fallback.
pub(crate) fn unwrap(data: &str) -> Result<String, CallbackError> {
    let Some(encoded) = data.strip_prefix(BASE64_MARKER) else {
        return Ok(data.to_owned());
    };
    let bytes = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|error| CallbackError::malformed(format!("invalid base64url payload: {error}")))?;
    String::from_utf8(bytes).map_err(|error| {
        CallbackError::malformed(format!("base64url payload is not UTF-8: {error}"))
    })
}

/// Characters that can be put into a URL without escaping.
pub(crate) fn is_url_safe(data: &str) -> bool {
    data.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~' | '%'))
}

/// Validates Telegram's `callback_data` limit.
pub(crate) fn check_len(data: &str) -> Result<(), CallbackError> {
    if data.len() > MAX_CALLBACK_DATA_BYTES {
        Err(CallbackError::TooLong {
            len: data.len(),
            max: MAX_CALLBACK_DATA_BYTES,
        })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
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
}
