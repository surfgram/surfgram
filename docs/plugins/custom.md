# Writing a plugin

A plugin can provide services, inject handler arguments, and inspect/block updates before handlers run.

## The `Plugin` trait

```rust
use surfgram::{Bot, BoxFuture, Context, Plugin, PluginFlow};

struct MyPlugin;

impl Plugin for MyPlugin {
    fn install(&self, bot: &Bot) {
        bot.extensions().insert(MyService::default());
    }

    fn before_update<'a>(&'a self, _ctx: &'a mut Context) -> BoxFuture<'a, PluginFlow> {
        Box::pin(async { PluginFlow::Continue })
    }

    fn id(&self) -> Option<&'static str> {
        Some("my-plugin")
    }
}

#[derive(Default)]
struct MyService;
```

- `install` runs when the plugin is added to a bot. Put shared services into `bot.extensions()`.
- `before_update` runs for every update before handlers. Return `PluginFlow::Block` to stop it.
- `id()` lets a configured plugin replace an earlier default with the same id.

## Per-update values (DI)

`Context` has `injected` values for the current update only. Middleware/plugins can insert them, and handlers can receive them as arguments.

```rust
use std::any::TypeId;
use surfgram::{BoxFuture, Context, Plugin, PluginFlow};

struct InjectUser;

impl Plugin for InjectUser {
    fn install(&self, _bot: &surfgram::Bot) {}

    fn before_update<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, PluginFlow> {
        Box::pin(async move {
            ctx.injected.insert(TypeId::of::<String>(), Box::new("Ada".to_string()));
            PluginFlow::Continue
        })
    }
}
```

## Handler argument extraction

Implement `FromContext` to make a type injectable into handlers:

```rust
use std::sync::Arc;
use surfgram::{BoxFuture, Context, FromContext};

struct MyService(Arc<String>);

impl FromContext for MyService {
    fn from_context(ctx: &Context) -> BoxFuture<'_, Option<Self>> {
        Box::pin(async move {
            ctx.extensions().get::<String>().map(MyService)
        })
    }
}
```

Returning `None` means this handler does not apply.

## Auto-install (compile-time plugin)

To install a plugin automatically when its crate is linked, register it with `inventory`:

```rust
use surfgram::{Bot, CompileTimePlugin};

fn install(bot: &Bot) {
    let _ = bot.clone().plugin(MyPlugin);
}

inventory::submit! {
    CompileTimePlugin::new("my-plugin", install)
}
```

This is how built-in plugins (`fsm`, `middleware`) install defaults.

## Macros

Handler macros in this codebase are built on `surfgram-macro-kit` (`HandlerBuilder`) and the generated trigger table. For a new plugin macro crate, follow the pattern used by `surfgram-fsm-derive`/`surfgram-middleware-derive`.