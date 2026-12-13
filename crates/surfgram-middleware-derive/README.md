# surfgram-middleware-derive

Proc-macro for `surfgram-middleware`.

Provides `#[middleware]` (and `#[middleware(order = N)]`) to register an async function as middleware.

The macro generates the middleware type and inventory registration. Re-exported by `surfgram-middleware`; use the `middleware` feature on `surfgram` in normal projects.