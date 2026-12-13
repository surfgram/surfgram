# surfgram-macro-kit

Building blocks for surfgram proc-macros.

Contains shared helpers used by handler/derive macros, including:

- `HandlerBuilder` for generating handler registration code
- trigger metadata generated from the Bot API schema

This crate is mainly for macro authors inside this workspace (for example plugin derive crates). It is not a stable public API.