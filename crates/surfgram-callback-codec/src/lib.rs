//! Typed compact `callback_data` codec for Telegram bots.
//!
//! Telegram callback data is limited to 64 bytes. This crate derives encoding
//! and decoding for structs/enums.
//!
//! ```
//! use surfgram_callback_codec::CallbackData;
//!
//! #[derive(CallbackData, Debug, PartialEq)]
//! #[callback(prefix = "product", version = 1)]
//! enum ProductCallback {
//!     Open { id: u64 },
//!     Page { page: u32 },
//! }
//!
//! let data = ProductCallback::Open { id: 123 }.encode().unwrap();
//! assert_eq!(data, "product.1.0.3f");
//! assert_eq!(ProductCallback::decode(&data).unwrap(), ProductCallback::Open { id: 123 });
//! ```
//!
//! ## Wire format
//!
//! Default [`TextCodec`] format:
//!
//! ```text
//! <prefix>.<version>.<body>
//! ```
//!
//! - `prefix` comes from `#[callback(prefix = "...")]`.
//! - `version` comes from `#[callback(version = N)]` (`1` by default).
//! - `body` is dot-separated positional fields.
//!
//! Integers use base 36, `bool` is `0`/`1`, strings are percent-encoded,
//! `Option<T>` is `~` / `-<value>`, nested callback types are wrapped as `( ... )`.
//! If the result is not URL-safe, it is wrapped as `b64.<base64url>`.
//!
//! ## Custom codecs and signing
//!
//! - [`CallbackData::encode_with`] / [`CallbackData::decode_with`] accept any [`CallbackCodec`].
//! - [`SignedCallbackData`] appends an HMAC signature ([`HmacSha256`] or custom [`Signer`]).

extern crate self as surfgram_callback_codec;
mod codec;
mod decode;
mod encode;
mod error;
mod signed;

pub use codec::{CallbackCodec, Decoded, TextCodec, MAX_CALLBACK_DATA_BYTES};
pub use decode::{Decoder, ValueDecoder};
pub use encode::{Encoder, ValueEncoder};
pub use error::CallbackError;

pub use signed::{HmacSha256, SignedCallbackData, Signer};
pub use surfgram_callback_codec_derive::CallbackData;

/// A type that can be encoded into Telegram's `callback_data`.
///
/// Derive it with [`CallbackData`](derive@CallbackData) and configure it with
/// `#[callback(prefix = "…", version = N)]`.
pub trait CallbackData: Sized {
    /// The automatic prefix of the payload. It appears before the version.
    const PREFIX: &'static str;

    /// The format version. Bump it when the meaning of fields changes.
    const VERSION: u8;

    /// Encodes the fields only. Used by codecs and nested values.
    #[doc(hidden)]
    fn to_body(&self) -> String;

    /// Decodes the fields only. Used by codecs and nested values.
    #[doc(hidden)]
    fn from_body(body: &str) -> Result<Self, CallbackError>;

    /// Encodes the value with the default [`TextCodec`].
    ///
    /// Returns [`CallbackError::TooLong`] if the result is longer than 64 bytes.
    fn encode(&self) -> Result<String, CallbackError> {
        self.encode_with(&TextCodec)
    }

    /// Encodes the value with a custom codec.
    ///
    /// The codec receives the prefix, the version and the field body; the result
    /// is still checked against the 64-byte limit.
    fn encode_with<C: CallbackCodec + ?Sized>(&self, codec: &C) -> Result<String, CallbackError> {
        let body = self.to_body();
        let data = codec.encode(Self::PREFIX, Self::VERSION, &body)?;
        codec::finish(data)
    }

    /// Decodes the value with the default [`TextCodec`].
    fn decode(data: &str) -> Result<Self, CallbackError> {
        Self::decode_with(data, &TextCodec)
    }

    /// Decodes the value with a custom codec.
    fn decode_with<C: CallbackCodec + ?Sized>(
        data: &str,
        codec: &C,
    ) -> Result<Self, CallbackError> {
        let plain = codec::unwrap(data)?;
        let decoded = codec.decode(&plain)?;
        if decoded.prefix != Self::PREFIX {
            return Err(CallbackError::Prefix {
                expected: Self::PREFIX,
                found: decoded.prefix,
            });
        }
        if decoded.version != Self::VERSION {
            return Err(CallbackError::Version {
                expected: Self::VERSION,
                found: decoded.version,
            });
        }
        Self::from_body(&decoded.body)
    }
}
