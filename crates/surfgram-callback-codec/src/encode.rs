//! Building the field body.

use crate::CallbackData;

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Builds the dot-separated field body of a callback value.
#[derive(Debug, Default)]
pub struct Encoder {
    out: String,
    fields: usize,
}

impl Encoder {
    /// Creates an empty encoder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finishes the body.
    pub fn finish(self) -> String {
        self.out
    }

    fn field(&mut self) -> ValueEncoder<'_> {
        if self.fields > 0 {
            self.out.push('.');
        }
        self.fields += 1;
        ValueEncoder { out: &mut self.out }
    }

    /// Writes the enum variant index as a field.
    pub fn variant(&mut self, index: u64) {
        self.u64(index);
    }

    /// Writes an unsigned integer field.
    pub fn u64(&mut self, value: u64) {
        self.field().u64(value);
    }

    /// Writes a signed integer field.
    pub fn i64(&mut self, value: i64) {
        self.field().i64(value);
    }

    /// Writes a 128-bit unsigned integer field.
    pub fn u128(&mut self, value: u128) {
        self.field().u128(value);
    }

    /// Writes a 128-bit signed integer field.
    pub fn i128(&mut self, value: i128) {
        self.field().i128(value);
    }

    /// Writes a boolean field.
    pub fn bool(&mut self, value: bool) {
        self.field().bool(value);
    }

    /// Writes a character field.
    pub fn char(&mut self, value: char) {
        self.field().char(value);
    }

    /// Writes a string field.
    pub fn string(&mut self, value: &str) {
        self.field().string(value);
    }

    /// Writes an `Option<T>` field.
    pub fn option<T>(&mut self, value: &Option<T>, encode: impl FnMut(&mut ValueEncoder<'_>, &T)) {
        self.field().option(value, encode);
    }

    /// Writes a nested callback value as a `(…)` field.
    pub fn nested<T: CallbackData>(&mut self, value: &T) {
        self.field().nested(value);
    }
}

/// Writes a single value without a field separator.
///
/// The derive uses it inside `Option` closures and nested values.
#[derive(Debug)]
pub struct ValueEncoder<'a> {
    out: &'a mut String,
}

impl ValueEncoder<'_> {
    /// Writes an unsigned integer.
    pub fn u64(&mut self, value: u64) {
        self.out.push_str(&encode_base36(value as u128));
    }

    /// Writes a signed integer.
    pub fn i64(&mut self, value: i64) {
        self.signed(value.is_negative(), value.unsigned_abs() as u128);
    }

    /// Writes a 128-bit unsigned integer.
    pub fn u128(&mut self, value: u128) {
        self.out.push_str(&encode_base36(value));
    }

    /// Writes a 128-bit signed integer.
    pub fn i128(&mut self, value: i128) {
        self.signed(value.is_negative(), value.unsigned_abs());
    }

    fn signed(&mut self, negative: bool, magnitude: u128) {
        if negative {
            self.out.push('-');
        }
        self.out.push_str(&encode_base36(magnitude));
    }

    /// Writes a boolean.
    pub fn bool(&mut self, value: bool) {
        self.out.push(if value { '1' } else { '0' });
    }

    /// Writes a character as a string.
    pub fn char(&mut self, value: char) {
        self.string(&value.to_string());
    }

    /// Writes a string, percent-encoding everything that is not URL-safe.
    pub fn string(&mut self, value: &str) {
        encode_string_into(self.out, value);
    }

    /// Writes an `Option<T>`: `~` for `None`, `-` and the value for `Some`.
    pub fn option<T>(
        &mut self,
        value: &Option<T>,
        mut encode: impl FnMut(&mut ValueEncoder<'_>, &T),
    ) {
        match value {
            None => self.out.push('~'),
            Some(value) => {
                self.out.push('-');
                encode(self, value);
            }
        }
    }

    /// Writes a nested callback value as `(body)`.
    pub fn nested<T: CallbackData>(&mut self, value: &T) {
        self.out.push('(');
        self.out.push_str(&value.to_body());
        self.out.push(')');
    }
}

/// Encodes an unsigned number in base 36 (digits then lowercase letters).
pub(crate) fn encode_base36(mut value: u128) -> String {
    if value == 0 {
        return "0".to_owned();
    }
    let mut digits = Vec::new();
    while value > 0 {
        let digit = (value % 36) as u8;
        digits.push(if digit < 10 {
            b'0' + digit
        } else {
            b'a' + digit - 10
        });
        value /= 36;
    }
    digits.reverse();
    String::from_utf8(digits).expect("base 36 digits are ASCII")
}

/// Percent-encodes bytes outside `[A-Za-z0-9_-]`.
pub(crate) fn encode_string_into(out: &mut String, value: &str) {
    for byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || *byte == b'_' || *byte == b'-' {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base36_matches_examples() {
        assert_eq!(encode_base36(0), "0");
        assert_eq!(encode_base36(35), "z");
        assert_eq!(encode_base36(36), "10");
        assert_eq!(encode_base36(123), "3f");
        assert_eq!(encode_base36(u128::MAX).len(), 25);
    }

    #[test]
    fn strings_never_contain_separators() {
        let mut out = String::new();
        encode_string_into(&mut out, "a.b, c%(d)~");
        assert_eq!(out, "a%2Eb%2C%20c%25%28d%29%7E");
    }

    #[test]
    fn encoder_separates_fields() {
        let mut encoder = Encoder::new();
        encoder.u64(1);
        encoder.string("x");
        encoder.option(&Some(2u64), |encoder, value| encoder.u64(*value));
        encoder.option(&None::<u64>, |_, _| {});
        assert_eq!(encoder.finish(), "1.x.-2.~");
    }
}
