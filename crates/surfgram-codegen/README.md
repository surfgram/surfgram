# surfgram-codegen

Code generator for surfgram. Reads the Telegram Bot API schema (`api.json`) and generates:

- Bot API types and method builders (`surfgram-core`)
- testing fixtures/helpers (`surfgram-testing`)
- macro/trigger support code (`surfgram-derive` / `surfgram-macro-kit`)

Internal build-time crate used by `build.rs`.