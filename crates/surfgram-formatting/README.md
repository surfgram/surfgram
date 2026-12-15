# surfgram-formatting

Formatting helpers for Telegram messages.

Provides builders for:

- `Html` - escaped HTML text
- `MarkdownV2` - escaped MarkdownV2 text
- `Entities` - plain text + `MessageEntity` ranges (no parse mode markup)

```toml
[dependencies]
surfgram = { version = "0.2", features = ["formatting"] }
```

```rust
use surfgram::formatting::prelude::*;
use surfgram::InputMessageEntity;

let html = Html::new().bold("Hello").text(" world").build();
let (text, entities): (String, Vec<InputMessageEntity>) =
    Entities::new().bold("Hello").text(" world").into_parts();
```

Use entities when the content comes from users and you want formatting without escaping markup manually.