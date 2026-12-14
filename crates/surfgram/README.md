# surfgram

Facade crate for the surfgram Telegram bot framework.

Re-exports the runtime (`Bot`, types, API methods, handler macros) and exposes plugins as Cargo features.

```toml
[dependencies]
surfgram = "0.1"
```

Features:

- `formatting` - HTML/MarkdownV2/entities helpers
- `fsm` - finite-state machines
- `middleware` - middleware and DI-style injection
- `callback-codec` - typed `callback_data` codec
- `deeplink` - deep link builder/parser
- `testing` - `MockBot` and fixtures for tests

```toml
[dependencies]
surfgram = { version = "0.1", features = ["fsm", "middleware"] }
```

See `docs/` for guides and examples.