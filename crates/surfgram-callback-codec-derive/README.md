# surfgram-callback-codec-derive

Proc-macro for `surfgram-callback-codec`.

Provides `#[derive(CallbackData)]` and the `#[callback(...)]` attribute (`prefix`, `version`).

The macro generates compact encode/decode implementations. Re-exported by `surfgram-callback-codec`; use the `callback-codec` feature on `surfgram` in normal projects.