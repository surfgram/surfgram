# Deeplink

Helpers for Telegram bot deep links.

```toml
[dependencies]
surfgram = { version = "0.1", features = ["deeplink"] }
```

> Use a recent `surfgram` release that includes this feature.

Build a link:

```rust
use surfgram::deeplink::DeepLink;

let link = DeepLink::bot("mybot").start("ref_42").unwrap();
assert_eq!(link, "https://t.me/mybot?start=ref_42");
```

Read the `/start` parameter in a handler:

```rust
use surfgram::deeplink::start_param;

let payload = start_param("/start ref_42");
assert_eq!(payload, Some("ref_42"));
```

<details>
<summary>What's going on here</summary>

- `DeepLink::bot("mybot")` creates a builder for `t.me/mybot`.
- `start("ref_42")` builds a `?start=` link. The parameter is validated (`A-Z a-z 0-9 _ -`, max 64 chars).
- `start_group(...)`, `start_group_admin(...)`, `start_app(...)`, `start_app_link(...)` build other deep link types.
- `start_param(text)` extracts the parameter from `/start <param>` or `/start@bot <param>`. It returns `None` when there is no parameter or the text is not a start command.

</details>