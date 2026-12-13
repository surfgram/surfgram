//! Errors returned while encoding or decoding callback data.

use std::fmt;

/// Everything that can go wrong with a callback payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallbackError {
    /// The encoded value does not fit into Telegram's limit.
    TooLong { len: usize, max: usize },
    /// The outer envelope could not be read.
    Malformed { reason: String },
    /// The payload belongs to another callback type.
    Prefix {
        expected: &'static str,
        found: String,
    },
    /// The payload uses another format version.
    Version { expected: u8, found: u8 },
    /// A field that the type needs is absent.
    MissingField { index: usize, kind: &'static str },
    /// A field is present but cannot be parsed.
    InvalidField {
        index: usize,
        kind: &'static str,
        value: String,
        reason: String,
    },
    /// The enum does not have a variant with this index.
    UnknownVariant { index: u64, type_name: &'static str },
    /// The value has data after the last declared field.
    Trailing { remaining: String },
    /// The HMAC signature did not verify.
    BadSignature,
}

impl CallbackError {
    pub(crate) fn malformed(reason: impl Into<String>) -> Self {
        Self::Malformed {
            reason: reason.into(),
        }
    }

    pub(crate) fn missing_field(index: usize, kind: &'static str) -> Self {
        Self::MissingField { index, kind }
    }

    pub(crate) fn invalid_field(
        index: usize,
        kind: &'static str,
        value: &str,
        reason: impl Into<String>,
    ) -> Self {
        Self::InvalidField {
            index,
            kind,
            value: value.to_owned(),
            reason: reason.into(),
        }
    }

    /// An enum variant index that the derive does not know.
    pub fn unknown_variant(index: u64, type_name: &'static str) -> Self {
        Self::UnknownVariant { index, type_name }
    }

    /// Data after the last field of the type.
    pub fn trailing(remaining: &str) -> Self {
        Self::Trailing {
            remaining: remaining.to_owned(),
        }
    }

    /// True when the only problem is the 64-byte limit.
    pub fn is_too_long(&self) -> bool {
        matches!(self, Self::TooLong { .. })
    }
}

impl fmt::Display for CallbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { len, max } => write!(
                f,
                "callback data is {len} bytes, but Telegram allows at most {max}"
            ),
            Self::Malformed { reason } => write!(f, "malformed callback data: {reason}"),
            Self::Prefix { expected, found } => {
                write!(
                    f,
                    "unexpected callback prefix: expected `{expected}`, found `{found}`"
                )
            }
            Self::Version { expected, found } => {
                write!(
                    f,
                    "unsupported callback version: expected {expected}, found {found}"
                )
            }
            Self::MissingField { index, kind } => {
                write!(f, "missing callback field #{index} ({kind})")
            }
            Self::InvalidField {
                index,
                kind,
                value,
                reason,
            } => write!(
                f,
                "invalid callback field #{index} ({kind}): `{value}` ({reason})"
            ),
            Self::UnknownVariant { index, type_name } => {
                write!(f, "unknown variant #{index} of `{type_name}`")
            }
            Self::Trailing { remaining } => {
                write!(f, "unexpected trailing callback data: `{remaining}`")
            }
            Self::BadSignature => write!(f, "callback data signature does not match"),
        }
    }
}

impl std::error::Error for CallbackError {}
