# surfgram-deeplink

Telegram deep link helpers for surfgram bots.

Build a link:

```rust
use surfgram_deeplink::DeepLink;

let link = DeepLink::bot("mybot").start("ref_42").unwrap();
assert_eq!(link, "https://t.me/mybot?start=ref_42");
```

Read the `/start` parameter:

```rust
use surfgram_deeplink::start_param;

assert_eq!(start_param("/start ref_42"), Some("ref_42"));
assert_eq!(start_param("/start@mybot ref_42"), Some("ref_42"));
assert_eq!(start_param("/start"), None);
```
