//! Compile-time registration: linking `surfgram-fsm` must install its defaults
//! on every new bot, without an explicit `Bot::plugin` call.

use std::sync::atomic::{AtomicUsize, Ordering};
use surfgram::testing::MockBot;

static INSTALLS: AtomicUsize = AtomicUsize::new(0);

fn count_install(_: &surfgram::Bot) {
    INSTALLS.fetch_add(1, Ordering::SeqCst);
}

inventory::submit! {
    surfgram::CompileTimePlugin::new("test-counter", count_install)
}

#[test]
fn linked_plugins_install_on_new_bots() {
    let before = INSTALLS.load(Ordering::SeqCst);
    let _bot = MockBot::new();
    assert!(
        INSTALLS.load(Ordering::SeqCst) > before,
        "a linked compile-time plugin was not installed"
    );
}

#[test]
fn fsm_registers_itself() {
    // Touching the crate forces the rlib to be linked into this test binary.
    let _ = surfgram_fsm::Scope::default();
    let names: Vec<_> = inventory::iter::<surfgram::CompileTimePlugin>
        .into_iter()
        .map(|plugin| plugin.name)
        .collect();
    assert!(
        names.contains(&"fsm"),
        "`surfgram-fsm` did not register its defaults: {names:?}"
    );
}
