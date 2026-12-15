# surfgram-callback-codec

Typed codec for Telegram `callback_data`.

It encodes callback payloads into a compact string (and checks Telegram's 64-byte limit), then decodes them back into your type.

```toml
[dependencies]
surfgram = { version = "0.2", features = ["callback-codec"] }
```

```rust
use surfgram::CallbackData;

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "item", version = 1)]
enum ItemCb {
    Open { id: u64 },
    Delete { id: u64 },
}

let data = ItemCb::Open { id: 7 }.encode().unwrap();
let parsed = ItemCb::decode(&data).unwrap();
assert_eq!(parsed, ItemCb::Open { id: 7 });
```

Notes:

- `prefix` and `version` protect against collisions and format changes.
- Fields are encoded in declaration order.
- For tamper-proof payloads, use `SignedCallbackData` with a signer (for example `HmacSha256`).