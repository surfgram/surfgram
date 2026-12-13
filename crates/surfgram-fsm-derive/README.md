# surfgram-fsm-derive

Proc-macros for `surfgram-fsm`.

Provides:

- `#[derive(Fsm)]` - marks an enum as FSM state
- `#[on_state(...)]` - handler that matches a specific FSM state pattern

This crate is re-exported by `surfgram-fsm`; depend on `surfgram-fsm` (or use the `fsm` feature on `surfgram`) instead of using it directly.