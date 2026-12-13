use surfgram_callback_codec::CallbackData;

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "t", version = 1)]
enum T {
    A { id: u8 },
}

#[test]
fn derives_callback_data() {
    let v = T::A { id: 1 };
    let encoded = v.encode().unwrap();
    assert_eq!(T::decode(&encoded).unwrap(), v);
}
