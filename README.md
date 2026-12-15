# Grand Line

A self-hosted workspace for one person directing a fleet of coding agents. Apache-2.0.

**Prototype branch.** Start with [checkpoints](docs/checkpoints.md), [product design](docs/design.md) and [adversarial review](docs/review.md). The experiments are independent. The UI uses fictional data.

## Try a two-minute catch-up

Run **just catch-up** (or **cargo run --locked -- walkthrough --catch-up**) and open [Grand Line](http://127.0.0.1:4783/). The first launch prepares three projects with different outcomes. The work and provider points are simulated. Rust runs the sample checks locally. The host readings are real.

1. Start a two-minute timer when the fleet appears. Which project needs a correction? Which passed? Which has recent activity without a result?
2. Open the first item in **Inbox**. Switch to **Log Pose** and select the blocked result. Can you tell which requirement failed and why?
3. Reopen that decision, choose an alternative and check the evidence. Mark it as read.
4. Stop with Ctrl+C. Run **just catch-up** again and refresh. Check the inbox and the corrected project's **History**.

<details>
<summary>Check your answers</summary>

Relay missed the delivery deadline after the 25-second outage. The two-minute retry took 95 seconds after reconnection. Choose **30 seconds** to pass both cases. Prism passed on both screens. Atlas paused and resumed with its decision still open. After the correction only Atlas should remain in the inbox. Relay should show two passing checks and be read through r4.

</details>

If port 4783 is busy, run **just catch-up 0** and open the printed address. On restart pass the port it printed, for example **just catch-up 50123**, to reconnect the original tab. A new port uses the same local database but has separate browser session storage.

The exercise saves to `grand-line-catch-up.sqlite` in the working directory and resumes on restart. To repeat from scratch, run the compiled binary with **walkthrough --catch-up** from another empty directory. The standard walkthrough below uses a separate file.

## Run the local walkthrough

Run **just walkthrough** (or **cargo run --locked -- walkthrough**) from this checkout and open [Grand Line](http://127.0.0.1:4783/). Pick Atlas, switch to Log Pose, inspect the sample evidence and choose Prefix index. The local sample check fails on “View”. Stop with Ctrl+C, start again and refresh to confirm that your choice survived. Reopen the decision and select Full text to pass both sample checks.

The server listens on loopback. Local host readings are real. Projects, agent work and provider points are fictional. Demo decisions, sample evidence and activity are saved in the dedicated `grand-line-walkthrough.sqlite` workspace. No harness starts. For a fresh run use **just walkthrough-scratch** (or **cargo run --locked -- walkthrough --scratch**). This keeps changes in memory until the server exits. Your saved walkthrough remains untouched.

After three failed automatic checks, a visible tab checks roughly every 30 seconds. **Check connection** tries immediately. Returning to a visible tab also checks the server. Reconnecting preserves the open review. Select **Review latest** if the decision changed while you were away.

If a save reply is interrupted, reload the same tab at the same address to compare the request with saved history. The dashboard never resends it automatically. Saved modes keep one pending revision and command per project in browser session storage until answered, dismissed or superseded. Scratch mode and browsers with storage disabled can compare only while the page stays open.

In **Recent changes**, choose **Inspect** beside a revision to open its history and any saved checks. The heading shows how far back you are looking. Use **Decisions only** in History to compare previous choices and checks without paging through pauses and resumes. Closing history keeps the current project and reading position unchanged.

Pick a project and switch to Board or Log Pose, then choose **Save start view**. New tabs at the dashboard root open that project and layout. A project link like [Relay](http://127.0.0.1:4783/#Relay) overrides the project. Open tabs keep their current view.

Under **Provider capacity**, select **Adjust reserve**. Try moving Codex from 20 to 35 points. Its free balance falls from 65 to 50. **Save reserve** changes the local simulation only. Existing allocations keep their original policy and evidence. To restore the starting balance, save 20 again. A competing edit requires **Reload policy** before another change.

To compare drafts without saving, expand **Preview worker routing** and select **Check route**. With the starting balances, a 15-point implementation task falls back to Codex. Draft a zero Antigravity reserve to see the primary route, or draft a 71-point Codex reserve to see why neither provider fits. Only **Save reserve** changes the policy.

Open **Local host** for machine capacity and Grand Line process memory and writes. Linux provides these counters. Run **just bench-walkthrough** for a release build measurement using a temporary saved database and Node. It measures the server and loopback requests, excluding browser rendering.

**just bench-history** uses Node with built-in `node:sqlite` to exercise ten concurrent readers against a temporary database with 20,000 changes after one decision.

**just walkthrough-test** runs the browser and crash recovery tests in disposable directories. It requires Node with built-in `node:sqlite`, Playwright and its Chromium browser. Use **just bench-browser** to measure warm navigation at 390 and 1280 pixels followed by one minute of visible idle polling. It reports response body bytes, DOM updates and available server process counters. Tests and benchmarks use their own loopback ports and leave the saved run alone.

**just reconnect-browser** stops a disposable server after it commits a decision and drops the response. The tab stays open through a one-minute outage. A second client changes the decision after restart. The test checks that the first tab reconciles the saved revision without resending it. An optional duration accepts 1 to 120 minutes.

**just soak-browser** keeps a desktop review open for ten minutes while a phone-sized tab alternates between hidden and visible. It changes Atlas twice per minute, checks that both tabs keep their place in Relay, then restarts the server to verify saved progress. Pass a duration from 1 to 60 minutes with **just soak-browser 1** for a quick run or **just soak-browser 60** for an hour. Each minute reports server counters, SQLite file size and Chromium heap and DOM counts after forced garbage collection. Visibility changes are simulated. The heap figures exclude the rest of the browser process.

### Run the compiled binary

Build with **cargo build --release --locked --target-dir target**. The executable embeds the dashboard and demo configuration. Copy `target/release/grand-line` into an empty writable directory on a compatible Linux system, run **./grand-line walkthrough** from there and open the printed address. No JavaScript build, Node installation or provider login is required to run it.

The default port is 4783. Use **./grand-line walkthrough --port 0** to select an available loopback port. Different ports still share a saved workspace if launched from the same directory. Use **--scratch** for an independent temporary session. **./grand-line walkthrough --help** lists the options.

## Explore the earlier interface sketches

Open **ui/index.html** from a local checkout, or run **just prototype** and open [the local workspace](http://127.0.0.1:4783/). Use the arrow keys or bottom switcher for Fleet, Focus and Inbox. Changes reset when you reload.

## Configure from GitHub

Start from [grand-line.toml](grand-line.toml) at the root of a public configuration repo. Pin a full commit. Stage a validated snapshot, review it and activate it locally. Requires curl for remote sources. Use a local file for offline operation.

```sh
cargo run -- config stage grand-line.toml
cargo run -- config status
```

Alternatively, stage the published example directly from GitHub.

```sh
source_ref=github:siddiqua1/grand-line@e1c38a38ce1d856a5d095b6db14005ffc3cc36c0
cargo run -- config stage "$source_ref"
```

Compare **pending** with **active**. To accept the pending settings, replace TICKET with the value from that preview. Activation consumes the ticket without reading the source again. Staging a different valid preview invalidates the old ticket.

```sh
cargo run -- config activate TICKET
cargo run -- serve
```

To undo the last activation, inspect **config status**, then run **cargo run -- config rollback REVISION** using the current revision. The first rollback restores built-in defaults if there was no prior configuration. Rollback clears any pending preview. Restart the server after changing settings.

The current directory holds one active snapshot, one pending preview and one undo slot in **grand-line-settings.sqlite**. The original file and source address are never stored. **config SOURCE** still previews without saving. **serve SOURCE** uses a temporary override for one server run. Opening the HTML directly uses built-in defaults.

The UI applies the initial layout (focus opens Focus, review opens Inbox, others open Fleet) and Codex reserve. The CLI simulator uses role mappings and reserves. The dashboard still has separate fictional balances. Source data never runs as code. The server binds to loopback. Keep it private.

## Simulate a shared subscription

Activate the local example above first. The older pinned example omits the optional fallback list. Each scenario gives every configured provider 100 synthetic points shared across projects. Reserves protect a percentage of that total. An omitted reserve defaults to zero. No harness starts and no account is contacted.

```sh
cargo run -- simulate morning claim atlas index implementation 90
cargo run -- simulate morning claim relay sync implementation 80
cargo run -- simulate morning claim atlas audit review 1
cargo run -- simulate morning status
```

The first claim uses the available Antigravity capacity. The second follows the implementation fallback to Codex. The last claim is blocked because only the 20-point Codex reserve remains. Check **decision.skipped** for the available and protected amounts. **projects** reports consumption by project and provider.

Claims persist in the workspace settings database. Repeating the same scenario, project and unit returns the original route and policy revision without spending again. Changing its role or cost is rejected. Blocked units remain eligible for retry. Changing policy does not replenish spent points. Use a different scenario name for a fresh window.

### Resume an interrupted unit on another provider

Activate the current local example first. Use synthetic labels for the base revision, evidence and outstanding work. These labels are stored locally and passed as command arguments. Keep private content out of them.

```sh
cargo run -- simulate switch claim atlas index implementation 90
cargo run -- simulate switch checkpoint atlas index base-1 unit-tests integration
cargo run -- simulate switch resume atlas index base-1 finish 20
cargo run -- simulate switch status
```

The original attempt keeps its 90 points on Antigravity. The resume command takes the source unit, expected base, fresh successor name and additional cost. It uses the same role and tries only providers later in the approved fallback order. Here Codex receives the remaining work. Repeating the command returns the original allocation. The capacity view shows which unit the new claim resumed.

To see a blocked transfer in a fresh **switch** scenario, try **90** instead of **20** in the resume command. Run **cargo run -- simulate switch serve** to see the request and the 10-point Codex shortfall. Retry with **20** in another terminal to complete the transfer. Refresh recalculates each later provider’s shortfall from current shared balances. If no provider follows the source in policy, the dashboard says so.

For a blocked handoff, **Retry preview** shows which provider would receive each request size at the current balances. For example, if the first two fallbacks have 10 and 40 points available, requests of 1–10 go to the first and 11–40 go to the second. A third provider with 30 available cannot receive a retry while those balances hold. The preview reserves nothing. A retry checks capacity again. Run **cargo test --locked --test configuration concurrent_git_retries** for a disposable four-provider fallback exercise.

A blocked attempt leaves the checkpoint open. A changed base blocks transfer. A changed policy requires reassessment. A completed handoff cannot be redirected. The label-only commands compare supplied values. Use the following exercise to check a real local artifact.

### Check a Git-backed handoff

Run **cargo test --locked --test configuration git_checkpoint** for a self-contained exercise. For manual use, prepare a trusted, disposable Git worktree in a separate directory called **fixture**. Commit a regular, non-executable file named **grand-line-evidence.json** at its root. Keep it under 4 KiB and use this record for the example.

```json
{"scenario":"pinned","project":"atlas","unit":"index","contract":1,"gate":"all-checks-v1","checks":[{"name":"unit","passed":true}]}
```

With the example configuration activated, run these from the Grand Line checkout.

```sh
cargo run -- simulate pinned claim atlas index implementation 90
cargo run -- simulate pinned approve-contract atlas index 0 unit
cargo run -- simulate pinned checkpoint-git atlas index fixture integration
cargo run -- simulate pinned resume-git atlas index fixture finish 20
```

The local operator supplies the current contract revision (zero initially) and 1–16 distinct check names. The **all-checks-v1** gate requires exactly those checks to pass, in any order. To tighten the example before resume, run **cargo run -- simulate pinned approve-contract atlas index 1 unit integration**. This invalidates the earlier pass even on unchanged HEAD. Commit evidence for contract 2 with both passing checks and repeat the checkpoint. Older fixtures without a contract need an initial approval and a new evidence record.

The checkpoint pins the HEAD commit and evidence blob. Resume checks the same commit and compares the artifact bytes against both the index and commit before allocating capacity. The dashboard shows the source unit and flags changed policy revisions. It omits the evidence and work details.

Use a recent Git supporting **--no-lazy-fetch**. The check reads a local snapshot and does not lock the checkout. Ordinary check names such as **unit** are self-reported. No worker starts.

#### Verify the configuration locally

For a fresh run of the example, commit a copy of [grand-line.toml](grand-line.toml) at the fixture root. Replace **unit** with **builtin.config-v1** in the check's **name** field and in the approval command. Keep the project and unit identifiers unchanged.

Both checkpoint and resume verify that this regular, non-executable file matches HEAD and the index, then apply the local configuration validator, including the 64 KiB limit, routing and reserve rules. The check never activates the file or runs repository code. The checkpoint's **verified** list contains only checks Grand Line computed. Unknown names under **builtin.** are rejected at approval.

### Reassess a handoff after a policy change

When the policy changes, **Pending handoffs** and the **policy_preview** field in scenario status show the source provider, role and later providers in routing order. Each candidate includes current available and reserved points. A missing role, missing source or empty fallback list explains why reassessment is blocked. The preview reads local settings and balances. It leaves Git inspection and approval to the explicit reassessment command.

Review **config status** and **simulate pinned status** before approving a new route. For a pending Git checkpoint on contract 1 with active policy 2, run the following from the same workspace.

```sh
cargo run -- simulate pinned reassess-git atlas index fixture 1 2
cargo run -- simulate pinned resume-git atlas index fixture finish 20
```

For the label exercise, use **cargo run -- simulate switch reassess atlas index base-1 2** before retrying the original resume command. Substitute the actual policy revision.

Reassessment approves the active routing order for this handoff and lists providers after the source. It requires the source and at least one later provider. It spends no points. The original allocation keeps its policy and cost. Git reassessment and resume both inspect the pinned evidence. A further policy or contract change requires fresh approval. Run **cargo test --locked --test configuration reassessment** for isolated examples.

### Inspect local host resources

Run **cargo run -- host** for a one-time JSON snapshot. On Linux the capacity dashboard also reads aggregate CPU utilization, available RAM and space available to the current user on the working directory’s filesystem. CPU excludes idle and I/O wait. It needs two samples between 200 milliseconds and 30 seconds apart. The CLI waits 250 milliseconds. The dashboard normally gets its first percentage on the second refresh.

The **Grand Line** row shows the dashboard server’s current and peak resident memory (RSS), Linux storage writes since the first successful sample and the average write rate between samples. The standalone command measures its own short-lived process. Write totals exclude earlier launcher and startup activity and reset when the server restarts. Linux process accounting can include reaped children. It cannot measure physical SSD wear or writes by separate CLI processes.

The server keeps CPU and write baselines in memory and reads counters only on report requests. No samples enter SQLite. Missing readings and unsupported platforms show unavailable, represented by JSON null. Linux counters can reflect a broader host than a container’s resource limits. These values do not change simulated allocations.

### Benchmark dashboard polling

Run **just bench-poll** to generate 1,000 reports in a release build against a disposable workspace with 30 projects and 30 pending handoffs. The test opens a read-only connection, warms it up and measures the same SQLite queries, host sampling and JSON serialization used by **/report**. It excludes fixture setup, HTTP transport and browser rendering. It runs without a server or provider calls.

The result includes median and 95th percentile times in microseconds, resident memory at the start, midpoint and end, and process storage writes during the measured loop. Unsupported counters return null. The test checks database bytes, modification time, directory contents and report data excluding host readings. **just check** runs a shorter 20-report version.

Run **cargo test --locked --bin grand-line polling_during** for a separate concurrency check. A reader polls while a second connection attempts 30 transfers. Each report must match a complete allocation state before or after the competing change.

### Check local CLI availability

Run **cargo run -- doctor** for a one-time check or **cargo run -- doctor --save** to update the capacity dashboard in this workspace. Use a trusted PATH. Each of Git, Codex, agy (Antigravity), OpenCode, Claude and Pi receives only **--version** with a five-second timeout. The saved batch contains tool identifiers, a start timestamp and outcomes. Grand Line discards command output. All scenarios in this workspace share the saved results.

To refresh just one tool, run **cargo run -- doctor --save codex**. Omit **--save** for a one-time check. Accepted names are **git**, **codex**, **antigravity** (or **agy**), **opencode**, **claude** and **pi**. Other tools keep their own results and expiry times. Reassessment and retry previews show the cached check alongside each candidate. An unavailable CLI can still receive a simulated allocation.

The dashboard reads cached results on refresh. It marks missing checks unknown and treats future timestamps or checks at least 15 minutes old as stale. If the report disconnects, the dashboard marks displayed CLI results stale until refresh succeeds. A pass means the command exited successfully. Authentication, account limits and repository permissions remain unchecked. Probe results do not affect simulated routing.

### Watch the scenario

**Needs attention only** filters pending handoffs to changed policies, missing or outdated evidence, failed inspections and capacity blocks. The summary counts each flagged handoff once even when it has several problems. The filter stays selected across refreshes. On disconnect the summary shows the last known counts.

Run **cargo run -- simulate morning serve** and open the [capacity dashboard](http://127.0.0.1:4783/). Stop other Grand Line servers on this port first. Issue claims from a second terminal in the same directory. Refresh manually or wait five seconds.

For the Git exercise, run **cargo run -- simulate pinned serve** between checkpoint and resume. Pending Git handoffs show counts of locally verified and self-reported checks at checkpoint time. Refresh reads stored counts without inspecting the checkout. Changing the contract hides previous counts until new evidence passes. If history is unavailable after an upgrade, repeat the original **checkpoint-git** command to recheck the same snapshot.

If **resume-git** cannot inspect the repository or the snapshot differs, the pending handoff shows **Resume inspection failed**. Check the repository path, HEAD, staged files and working files. Repeat **checkpoint-git** with the original arguments to clear the warning without allocating capacity, or retry **resume-git**. A valid retry clears the warning even when capacity blocks the transfer. The dashboard retains the original checkpoint counts for context.

The dashboard shows only the named scenario. It displays the current policy, synthetic balances, project totals and the ten latest successful allocations. Each claim retains its original policy revision and fallback flag. A reserve shortfall means earlier allocations left less than the current policy protects. The CLI still reports individual blocked attempts. Neither the read-only dashboard nor its report endpoint queries a live account.

For successful fallback allocations, **Latest claims** lists providers skipped for insufficient capacity and the points available and reserved at allocation time. Those figures stay fixed across policy changes and CLI replays. A handoff can go straight to the next provider with no skipped candidates. Older fallback claims with no saved record show **Routing history unavailable**. Run **cargo test --locked --test configuration competing_handoffs** to exercise two projects competing for the same remaining points.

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
