# Formatting

Helpers for HTML/MarkdownV2/entities.

```toml
[dependencies]
surfgram = { version = "0.2", features = ["formatting"] }
```

> Use a recent `surfgram` release that includes this feature.

```rust
use surfgram::formatting::prelude::*;
use surfgram::{InputMessageEntity, SendMessageParamsParseMode};

let html = Html::new().bold("Hello").text(" world").build();
let md = MarkdownV2::new().bold("Hello").text(" world").build();
let (text, entities): (String, Vec<InputMessageEntity>) =
    Entities::new().bold("Hello").text(" world").into_parts();

let _ = (html, md, text, entities, SendMessageParamsParseMode::HTML);
```

<details>
<summary>What's going on here</summary>

- `Html`/`MarkdownV2` build escaped formatted strings.
- `Entities` builds plain text plus entity ranges (UTF-16 offsets as Telegram expects).
- Use entities when you want formatting without parse-mode markup.

</details>