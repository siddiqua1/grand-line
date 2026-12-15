default:
    @just --list

check:
    cargo fmt --all --check
    node --check ui/prototype.js
    cargo clippy --locked --workspace --all-targets -- -D warnings
    deslop-please --lang rust
    cargo test --locked --workspace

demo:
    cargo run --locked -- demo

prototype:
    cargo run --locked -- serve
