# surfgram-core

Core runtime for surfgram.

- `Bot` and runtime configuration (polling/webhooks, shutdown, limits)
- generated Telegram Bot API types and methods
- update dispatch and handler execution
- handler argument extraction (DI by type)
- plugin/extension primitives (`Plugin`, `Extensions`, `FromContext`)
- upload/download helpers

Re-exported by `surfgram`.