# Grand Line

A self-hosted workspace for one person directing a fleet of coding agents. Apache-2.0.

**Prototype branch.** Start with [checkpoints](docs/checkpoints.md), [product design](docs/design.md) and [adversarial review](docs/review.md). The experiments are independent. The UI uses fictional data.

## Try the interface

Open **ui/index.html** from a local checkout, or run **just prototype** and open [the local workspace](http://127.0.0.1:4783/). Use the arrow keys or bottom switcher for Fleet, Focus and Inbox. Changes reset when you reload.

## Configure from GitHub

Start from [grand-line.toml](grand-line.toml) at the root of a public configuration repo. Pin a full commit. Preview the validated values first, then pass the same source to the server. Requires curl for remote sources. Use a local file for offline operation.

```sh
cargo run -- config grand-line.toml
cargo run -- serve grand-line.toml
```

Try the published example with the following commands.

```sh
source_ref=github:siddiqua1/grand-line@e1c38a38ce1d856a5d095b6db14005ffc3cc36c0
cargo run -- config "$source_ref"
cargo run -- serve "$source_ref"
```

The UI applies the initial layout (focus opens Focus, review opens Inbox, others open Fleet) and Codex reserve. Role mappings are preview-only. Source data never runs as code. The server binds to loopback. Keep it private.

## Try the Rust experiments

```sh
cargo run -- doctor
cargo run -- usage
cargo run -- demo scratch.sqlite
cargo run -- demo scratch.sqlite
just check
```

Doctor probes installed executable versions. Usage starts the installed Codex app server over stdio for a read-only rate-limit query and prints numeric window data. It requires an existing login. Demo uses synthetic balances and a real Git version probe. Run one demo process at a time with a disposable database. The second run shows saved events without repeating the completed probe. No argument uses in-memory storage.

Use a current Rust toolchain with Clippy and rustfmt, a C compiler for bundled SQLite, Git, Node.js, just and deslop-please for the full check.

## Follow a real local checkpoint

In one terminal run **cargo run -- checkpoint serve**. Open [the read-only checkpoint](http://127.0.0.1:4783/). Stop the simulated dashboard first because they share a port. Use another terminal in the same directory for the following steps.

```sh
cargo run -- checkpoint propose "Check Git availability"
cargo run -- checkpoint status
cargo run -- checkpoint approve 1
cargo run -- checkpoint verify 2
```

Use the returned revision at each step. The example assumes a fresh database. A new proposal supersedes the old decision. Only the fixed Git version probe runs. The goal text is a label, never a command. The disposable database is grand-line-prototype.sqlite. Keep goals free of private information as any local process can see this preview.

Verification records a start revision before launching Git. The supervisor gives the direct child five seconds, discards output and records the result separately. A superseding goal is blocked during this interval. If the supervisor exits before recording a result, read **checkpoint status** and use **cargo run -- checkpoint recover 3** with the actual start revision. Recovery requires the supervisor lock to be free and records an unknown outcome. Check for surviving processes before proposing a fresh goal. Keep the SQLite file and its adjacent lock file together on local storage.

While a probe is running, use **cargo run -- checkpoint cancel 3** with the start revision. Check status for confirmation. A request alone does not prove termination. If the supervisor exits while cancellation is pending, recover using the latest cancellation revision. The outcome remains unknown and a new attempt requires fresh approval.

On Linux the supervisor signals the dedicated process group on cancellation, timeout and normal exit. This covers descendants that stay in the group while the supervisor is alive. Other platforms currently stop only the direct child. The probe is restricted to Git version checks.
