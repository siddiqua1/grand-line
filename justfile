default:
    @just --list

check:
    cargo fmt --all --check
    node --check ui/prototype.js
    node --check ui/live.js
    node --check ui/capacity.js
    node --check ui/walkthrough.js
    node --check tests/walkthrough.mjs
    node --check tests/walkthrough-server.mjs
    node --check tests/recovery.mjs
    node --check tests/reconnect.mjs
    node --check tests/bench-walkthrough.mjs
    node --check tests/bench-browser.mjs
    node --check tests/soak-browser.mjs
    node --check tests/bench-history.mjs
    cargo clippy --locked --workspace --all-targets -- -D warnings
    deslop-please --lang rust
    cargo test --locked --workspace
    node --test tests/live.mjs tests/capacity.mjs

demo:
    cargo run --locked -- demo

prototype:
    cargo run --locked -- serve

bench-poll:
    cargo test --locked --release --bin grand-line polling_leaves_populated_workspace_unchanged -- --nocapture

walkthrough port="4783":
    cargo run --locked -- walkthrough --port {{quote(port)}}

catch-up port="4783":
    cargo run --locked -- walkthrough --catch-up --port {{quote(port)}}

walkthrough-scratch port="4783":
    cargo run --locked -- walkthrough --scratch --port {{quote(port)}}

walkthrough-test:
    cargo build --locked --target-dir target
    node --test tests/walkthrough.mjs
    node --test tests/recovery.mjs

bench-walkthrough:
    cargo build --release --locked --target-dir target
    node --test tests/bench-walkthrough.mjs

bench-browser:
    cargo build --release --locked --target-dir target
    node --test tests/bench-browser.mjs

bench-history:
    cargo build --release --locked --target-dir target
    node --test tests/bench-history.mjs

soak-browser minutes="10":
    cargo build --release --locked --target-dir target
    GRAND_LINE_SOAK_MINUTES={{quote(minutes)}} node --test tests/soak-browser.mjs

reconnect-browser minutes="1":
    cargo build --release --locked --target-dir target
    GRAND_LINE_OUTAGE_MINUTES={{quote(minutes)}} node --test tests/reconnect.mjs
