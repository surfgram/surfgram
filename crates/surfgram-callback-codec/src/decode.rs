//! Reading the field body.

use crate::{CallbackData, CallbackError};

/// Reads the dot-separated field body of a callback value.
#[derive(Debug)]
pub struct Decoder<'a> {
    rest: &'a str,
    done: bool,
    index: usize,
}

impl<'a> Decoder<'a> {
    /// Starts reading a body.
    pub fn new(body: &'a str) -> Self {
        Self {
            rest: body,
            done: false,
            index: 0,
        }
    }

    /// True when every field has been consumed.
    pub fn is_empty(&self) -> bool {
        self.done && self.rest.is_empty()
    }

    /// The unconsumed text, used in error messages.
    pub fn remaining(&self) -> &'a str {
        self.rest
    }

    fn next(&mut self, kind: &'static str) -> Result<ValueDecoder<'a>, CallbackError> {
        if self.done {
            return Err(CallbackError::missing_field(self.index, kind));
        }
        let (field, rest) = match split_top_level(self.rest) {
            Some((field, rest)) => (field, rest),
            None => {
                let field = self.rest;
                self.done = true;
                (field, "")
            }
        };
        self.rest = rest;
        self.index += 1;
        Ok(ValueDecoder {
            text: field,
            index: self.index,
            kind,
        })
    }

    /// Reads an unsigned integer field.
    pub fn u64(&mut self) -> Result<u64, CallbackError> {
        self.next("u64")?.u64()
    }

    /// Reads an unsigned integer field and converts it to `T`.
    pub fn uint<T: TryFrom<u64>>(&mut self) -> Result<T, CallbackError> {
        self.next("integer")?.uint()
    }

    /// Reads a signed integer field.
    pub fn i64(&mut self) -> Result<i64, CallbackError> {
        self.next("i64")?.i64()
    }

    /// Reads a signed integer field and converts it to `T`.
    pub fn int<T: TryFrom<i64>>(&mut self) -> Result<T, CallbackError> {
        self.next("integer")?.int()
    }

    /// Reads a 128-bit unsigned integer field.
    pub fn u128(&mut self) -> Result<u128, CallbackError> {
        self.next("u128")?.u128()
    }

    /// Reads a 128-bit signed integer field.
    pub fn i128(&mut self) -> Result<i128, CallbackError> {
        self.next("i128")?.i128()
    }

    /// Reads a boolean field.
    pub fn bool(&mut self) -> Result<bool, CallbackError> {
        self.next("bool")?.bool()
    }

    /// Reads a character field.
    pub fn char(&mut self) -> Result<char, CallbackError> {
        self.next("char")?.char()
    }

    /// Reads a string field.
    pub fn string(&mut self) -> Result<String, CallbackError> {
        self.next("String")?.string()
    }

    /// Reads an `Option<T>` field.
    pub fn option<T>(
        &mut self,
        decode: impl FnOnce(&mut ValueDecoder<'a>) -> Result<T, CallbackError>,
    ) -> Result<Option<T>, CallbackError> {
        self.next("Option")?.option(decode)
    }

    /// Reads a nested callback value.
    pub fn nested<T: CallbackData>(&mut self) -> Result<T, CallbackError> {
        self.next("nested callback data")?.nested()
    }
}

/// Reads a single field value.
#[derive(Debug)]
pub struct ValueDecoder<'a> {
    text: &'a str,
    index: usize,
    kind: &'static str,
}

impl<'a> ValueDecoder<'a> {
    fn invalid(&self, reason: impl Into<String>) -> CallbackError {
        CallbackError::invalid_field(self.index, self.kind, self.text, reason)
    }

    /// Reads an unsigned integer.
    pub fn u64(&self) -> Result<u64, CallbackError> {
        parse_base36(self.text)
            .and_then(|value| u64::try_from(value).ok())
            .ok_or_else(|| self.invalid("expected an unsigned integer in base 36"))
    }

    /// Reads an unsigned integer and converts it to `T`.
    pub fn uint<T: TryFrom<u64>>(&self) -> Result<T, CallbackError> {
        let value = self.u64()?;
        T::try_from(value).map_err(|_| self.invalid("integer is out of range"))
    }

    /// Reads a signed integer.
    pub fn i64(&self) -> Result<i64, CallbackError> {
        let (negative, digits) = match self.text.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, self.text),
        };
        let magnitude = parse_base36(digits)
            .ok_or_else(|| self.invalid("expected a signed integer in base 36"))?;
        let limit = i64::MAX as u128 + 1;
        if magnitude > limit {
            return Err(self.invalid("integer is out of range for i64"));
        }
        if negative {
            Ok((magnitude as i128).wrapping_neg() as i64)
        } else if magnitude == limit {
            Err(self.invalid("integer is out of range for i64"))
        } else {
            Ok(magnitude as i64)
        }
    }

    /// Reads a signed integer and converts it to `T`.
    pub fn int<T: TryFrom<i64>>(&self) -> Result<T, CallbackError> {
        let value = self.i64()?;
        T::try_from(value).map_err(|_| self.invalid("integer is out of range"))
    }

    /// Reads a 128-bit unsigned integer.
    pub fn u128(&self) -> Result<u128, CallbackError> {
        parse_base36(self.text)
            .ok_or_else(|| self.invalid("expected an unsigned integer in base 36"))
    }

    /// Reads a 128-bit signed integer.
    pub fn i128(&self) -> Result<i128, CallbackError> {
        let (negative, digits) = match self.text.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, self.text),
        };
        let magnitude = parse_base36(digits)
            .ok_or_else(|| self.invalid("expected a signed integer in base 36"))?;
        let limit = i128::MAX as u128 + 1;
        if magnitude > limit {
            return Err(self.invalid("integer is out of range for i128"));
        }
        if negative {
            Ok((magnitude as i128).wrapping_neg())
        } else if magnitude == limit {
            Err(self.invalid("integer is out of range for i128"))
        } else {
            Ok(magnitude as i128)
        }
    }

    /// Reads a boolean.
    pub fn bool(&self) -> Result<bool, CallbackError> {
        match self.text {
            "1" => Ok(true),
            "0" => Ok(false),
            _ => Err(self.invalid("expected `0` or `1`")),
        }
    }

    /// Reads a character.
    pub fn char(&self) -> Result<char, CallbackError> {
        let value = decode_string(self.text).map_err(|reason| self.invalid(reason))?;
        let mut chars = value.chars();
        match (chars.next(), chars.next()) {
            (Some(value), None) => Ok(value),
            _ => Err(self.invalid("expected exactly one character")),
        }
    }

    /// Reads a percent-encoded string.
    pub fn string(&self) -> Result<String, CallbackError> {
        decode_string(self.text).map_err(|reason| self.invalid(reason))
    }

    /// Reads an `Option<T>`: `~` for `None`, `-` and the value for `Some`.
    pub fn option<T>(
        &self,
        decode: impl FnOnce(&mut ValueDecoder<'a>) -> Result<T, CallbackError>,
    ) -> Result<Option<T>, CallbackError> {
        if self.text == "~" {
            return Ok(None);
        }
        let Some(rest) = self.text.strip_prefix('-') else {
            return Err(self.invalid("expected `~` for None or `-` followed by a value"));
        };
        let mut inner = ValueDecoder {
            text: rest,
            index: self.index,
            kind: self.kind,
        };
        decode(&mut inner).map(Some)
    }

    /// Reads a nested `(body)` value.
    pub fn nested<T: CallbackData>(&self) -> Result<T, CallbackError> {
        let inner = self
            .text
            .strip_prefix('(')
            .and_then(|text| text.strip_suffix(')'))
            .ok_or_else(|| self.invalid("expected a nested `(…)` value"))?;
        T::from_body(inner)
    }
}

/// Splits at the first top-level `.`, ignoring dots inside `(…)` and `[…]`.
fn split_top_level(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '.' if depth == 0 => return Some((&text[..index], &text[index + 1..])),
            _ => {}
        }
    }
    None
}

/// Parses an unsigned base-36 number.
fn parse_base36(text: &str) -> Option<u128> {
    if text.is_empty() {
        return None;
    }
    let mut value = 0u128;
    for byte in text.bytes() {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'z' => byte - b'a' + 10,
            b'A'..=b'Z' => byte - b'A' + 10,
            _ => return None,
        };
        value = value.checked_mul(36)?.checked_add(digit as u128)?;
    }
    Some(value)
}

/// Decodes a percent-encoded UTF-8 string.
fn decode_string(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return Err("truncated percent escape".to_owned());
            }
            let high =
                hex_value(bytes[index + 1]).ok_or_else(|| "invalid percent escape".to_owned())?;
            let low =
                hex_value(bytes[index + 2]).ok_or_else(|| "invalid percent escape".to_owned())?;
            out.push((high << 4) | low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).map_err(|error| format!("invalid UTF-8: {error}"))
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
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
}
