# surfgram

Facade crate for the surfgram Telegram bot framework.

Most projects should depend on this crate. It re-exports the runtime (`Bot`, types, API methods, handler macros) and exposes plugins behind Cargo features.

```toml
[dependencies]
surfgram = "0.1"
```

Optional features:

- `formatting` - HTML/MarkdownV2/entities helpers
- `fsm` - finite-state machines
- `middleware` - middleware and DI-style injection
- `callback-codec` - typed `callback_data` codec
- `testing` - `MockBot` and fixtures for tests

```toml
[dependencies]
surfgram = { version = "0.1", features = ["fsm", "middleware"] }
```

See the repository `README.md` and `docs/` for guides and examples.