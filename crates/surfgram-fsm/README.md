# surfgram-fsm

Finite-state machine plugin for surfgram.

It lets you model dialog state as an enum and run handlers only when the current state matches.

```toml
[dependencies]
surfgram = { version = "0.2", features = ["fsm"] }
```

```rust
use surfgram::fsm::{Flow, Fsm};
use surfgram::Message;

#[derive(Fsm, Clone, Debug)]
enum Form {
    Name,
    Age { name: String },
}

#[surfgram::on_message("/start")]
async fn start(message: Message, flow: Flow<Form>) {
    flow.set(Form::Name).await;
    let _ = message.send_message("Name?").await;
}

#[surfgram::on_state(Form::Name)]
async fn name(message: Message, flow: Flow<Form>) {
    let name = message.text.clone().unwrap_or_default();
    flow.set(Form::Age { name }).await;
}
```

Notes:

- `Flow<T>` is injected into handlers (DI by type).
- State is stored in memory by default.
- The plugin installs automatically when the crate is linked; use `Bot::plugin(FsmPlugin::new()...)` to configure scope/storage.