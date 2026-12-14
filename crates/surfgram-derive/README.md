# surfgram-derive

Proc-macros for surfgram.

- `#[surfgram::bot]` - wraps async `main` with a Tokio runtime
- `#[surfgram::on_<update>(...)]` - registers update handlers

Re-exported by `surfgram-core` / `surfgram`.