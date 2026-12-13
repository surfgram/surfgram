# Contributing

- Keep changes small and focused.
- Run checks before opening a PR:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

- Add or update examples/tests when behavior changes.

## Adding a plugin

- Add crates: `crates/surfgram-<name>/` (runtime) and `crates/surfgram-<name>-derive/` (macro, if needed).
- Register them in workspace `Cargo.toml`.
- Wire the feature in `crates/surfgram/Cargo.toml` (optional dep + feature + re-export).
- If the plugin should auto-install, register it via `CompileTimePlugin` + `inventory`.
- Add docs: `docs/plugins/<name>.md` and link it from `docs/README.md`.
- Add an example crate in `examples/<name>/` (add it to workspace members).
- Add tests (`tests/` next to `src/`).