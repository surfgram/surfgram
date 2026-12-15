# Callback data

Typed callback payloads for inline buttons.

```toml
[dependencies]
surfgram = { version = "0.2", features = ["callback-codec"] }
```

> Use a recent `surfgram` release that includes this feature.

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

<details>
<summary>What's going on here</summary>

- `#[derive(CallbackData)]` generates encode/decode for the type.
- `prefix` and `version` are included in the payload, so different callback types don't collide.
- `encode()` returns a compact string that fits Telegram's 64-byte `callback_data` limit (or returns an error).
- `decode()` validates prefix/version/shape and returns a typed value.

</details>

For signed payloads, use `SignedCallbackData` with a signer (for example `HmacSha256`).