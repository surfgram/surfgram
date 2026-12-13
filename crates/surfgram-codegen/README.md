# surfgram-codegen

Code generator for surfgram.

It reads the Telegram Bot API schema (`api.json`) and generates:

- Bot API types and method builders (`surfgram-core`)
- testing fixtures/helpers (`surfgram-testing`)
- macro/trigger support code (`surfgram-macros` / macro-kit)

This is an internal build-time crate used by `build.rs`.