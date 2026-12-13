# Contributing

- Keep changes small and focused.
- Run checks before opening a PR:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

- Add or update examples/tests when behavior changes.
