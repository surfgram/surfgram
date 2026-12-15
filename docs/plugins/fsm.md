# FSM

Finite-state machine plugin for dialog flows.

```toml
[dependencies]
surfgram = { version = "0.1", features = ["fsm"] }
```

> Use a recent `surfgram` release that includes this feature.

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
    let _ = message.send_message("Age?").await;
}

#[surfgram::on_state(Form::Age { name })]
async fn age(message: Message, flow: Flow<Form>) {
    let _ = message.send_message(format!("{name}, ok")).await;
    flow.clear().await;
}
```

<details>
<summary>What's going on here</summary>

- `#[derive(Fsm)]` makes the enum usable as FSM state.
- `Flow<Form>` is injected into the handler (DI). It reads/updates state for the current user/chat.
- `flow.set(...)` stores the next state.
- `#[surfgram::on_state(Form::Name)]` runs only when the stored state matches the pattern.
- `flow.clear().await` removes the state when the flow is done.

</details>

State is stored in memory by default. To customize storage/scope, install the plugin explicitly:

```rust
use surfgram::fsm::{FsmPlugin, Scope};

let bot = surfgram::Bot::new(token).plugin(FsmPlugin::new().scope(Scope::ChatUser));
```