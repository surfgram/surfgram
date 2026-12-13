# surfgram-derive

Core proc-macros for surfgram.

Provides:

- `#[surfgram::bot]` - wraps async `main` with a Tokio runtime
- `#[surfgram::on_<update>(...)]` - registers update handlers (for every Bot API update kind)

The macros generate handler registration and argument extraction code. This crate is internal and re-exported by `surfgram-core` / `surfgram`.