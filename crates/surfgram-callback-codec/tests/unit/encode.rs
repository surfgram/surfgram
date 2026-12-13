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
