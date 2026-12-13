# surfgram-core

Core runtime for surfgram.

This crate contains:

- `Bot` and runtime configuration (polling/webhooks, shutdown, limits)
- generated Telegram Bot API types and methods
- update dispatch and handler execution
- handler argument extraction (DI by type)
- plugin/extension primitives (`Plugin`, `Extensions`, `FromContext`)
- upload/download helpers

It is re-exported by `surfgram`. Use `surfgram` directly unless you are building on top of the core internals.