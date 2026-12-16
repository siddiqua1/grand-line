# Grand Line testing handoff

Start with **just catch-up** on the prototype branch. Open the address printed by the server. Use [the two-minute exercise and answer key](../README.md#try-a-two-minute-catch-up) for the first pass. The three projects and their resource allocations are fictional. The local checker, SQLite saves and Linux machine measurements are real. No provider runs.

## What to check on return

- **Before opening a project**, can you distinguish a failed check from activity with no new result? Note what led you to the first decision.
- **While reviewing**, switch between Board and Log Pose. Does the blocked node explain which requirement needs attention? Open History and filter to decisions to compare the first attempt with the correction.
- **After restarting**, does the result still match your choice? If you saved a start view, open the root address in a new tab without a project fragment.
- **Optional second window**, leave an old result open while changing it elsewhere. Check that the first window explains what changed and keeps the earlier evidence visible until you select Review latest.

The walkthrough uses a single loopback server. Cross-window checks on one computer do not establish Android support or multi-machine synchronization. The main feedback to collect is how long triage took, which evidence was hard to find and what you expected to happen next.

The entries below are a chronological build log. The earliest experiments have different commands and sample data.

## First build

### Initial prototype exercise

1. **Fleet** — Find the project with a six-second heartbeat and no new evidence for 48 minutes. Open the proof behind a progress bullet. Is the stall obvious?
2. **Focus** — Compare Board and Graph for Atlas, inspect an agent, then ask the coordinator about progress. Which view makes the next dependency clearer?
3. **Inbox** — Choose an index strategy, review the next decision, then return to Atlas. Does the new state communicate enough without a transcript?
4. **Capacity** — Change the reserve in Usage. Decide whether creative capacity should be a named reservation or a simple percentage.
5. **Onboarding** — Try the pinned configuration in the [README](../README.md). Should initial setup offer a branch picker that resolves to an immutable revision?

### Initial evidence

- All 21 independent design reviews returned. [Findings and release conditions](review.md) explain the single-authority first milestone.
- The UI worker exercised simulated interactions in Chromium at 320, 390, 768, 1024 and 1440 pixels before configuration wiring. Physical Android and human triage timing remain untested.
- Pinned GitHub configuration successfully started the Rust server. HTTP checks matched both static assets and rejected an unrelated file. One Linux debug sample after serving the assets measured 2,780 KiB PSS and 5,144 KiB RSS. This is a static server baseline, excluding browser and agents.
- The Codex adapter returned a primary window on the development host. No inference requested. Installed harness version probes are separate from sign-in and repository readiness.
- Seven Rust tests passed, including restart after an interrupted claim, targeted event replay, protected capacity and configuration rejection. The demo does no external delivery. A completed probe is evidence of Git availability only.

## Next build passes

1. Connect one loopback client to a live local operation. Show an event cursor, progress vs heartbeat, a revision-bound decision and a verified result after restart. Keep simulated layouts available.
2. Add explicit config activation and rollback, role routing, a quota reservation shared across attempts and a handoff fixture. Test duplicate claims and stale approvals.
3. Prove process containment, timeouts, pause and reconciliation with a disposable local worker. Measure bounded writes and resident memory under ten simulated sessions.
4. Add a small graph with dependency validation, addressed messages, reviewer evidence and a lighthouse. Add client continuity and mobile triage tests.
5. Keep real model dispatch, remote control, production deployment, cross-machine consensus and durable knowledge exports gated until their safety and usability prerequisites are verified. Preserve decisions for owner review.

## Second checkpoint · local decision

The [local checkpoint exercise](../README.md#follow-a-real-local-checkpoint) now records a goal, accepts a CLI decision and verifies Git availability. A separate read-only loopback page polls the latest revision. The manual smoke test saw revisions 1 through 3 across separate processes, rejected a replayed approval, returned 403 on an unexpected Host and 404 for the snapshot on the simulation server. Eight Rust tests passed. This isolates the human decision from the fictional fleet. The next step is a shared event cursor and real operation state, then scoped worker execution.

## Third checkpoint · reconnect and replay

Run the local checkpoint exercise above. Keep the page open, stop the server, approve and verify from the CLI, then restart the server. The timeline shows the most recent eight transitions. The server response time is independent of the last verified Git probe. The page hides action hints while disconnected or catching up.

The loopback smoke test retrieved revisions 2 and 3 after restarting from cursor 1. A repeat read returned no events, and a negative cursor returned HTTP 400. The replay test covered 40 revisions across bounded pages. A simulated client test checked stale hints and recovery. Gate results were nine Rust tests and one Node test passing. Physical browser reconnection remains unverified.

This cursor applies to one append-only checkpoint database. Replacing the database with another at the same or higher revision requires reloading the page. There is no worker heartbeat yet. Next, connect a bounded disposable worker to the checkpoint flow, including timeout and interrupted-process recovery.

## Fourth checkpoint · interrupted local probe

The fixed Git version check consumes one approval and records its start before launch. The read-only timeline exposes both start and outcome. Recovery is explicit, scoped to the start revision and blocked while the supervisor holds its lock. It never relaunches the check. See the [local exercise](../README.md#follow-a-real-local-checkpoint).

A Linux smoke test killed the supervisor while a disposable local Git stand-in slept. A competing verify and premature recovery both failed. Recovery after exit recorded an unknown result, replay was rejected and the revision stayed unchanged after the stand-in exited. A separate timeout test stopped a ten-second sleeper with a 50 ms limit. The normal direct-child limit is five seconds. The full gate passed 13 Rust tests and one Node test.

The lock guards the supervisor only. A child can outlive a crashed supervisor, and arbitrary descendants are not contained. This remains a read-only fixed probe. Next, exercise process-tree containment and cancellation with a disposable fixture before allowing general worker commands.

## Fifth checkpoint · supervised cancellation

The local CLI accepts a revision-bound cancellation request. The live timeline separates the request from its confirmation and shows recovery instructions. Publishing a result is serialized with cancellation. If cancellation wins, a late result cannot count as passing evidence.

Two Linux integration fixtures launched a disposable Git stand-in with a sleeping child. The child stopped both on cancellation and after normal parent exit. Tests also covered stale requests, interrupted cancellation, replacement blocking and refusal to reuse an approval. The full gate passed 16 Rust tests and one Node test.

This is process-group cleanup with a live supervisor. A detached process or a supervisor crash can still leave work running. Non-Linux targets retain direct-child cleanup and were not tested here. Keep general commands disabled. Next, test an independent lifetime guard for supervisor death or advance the configuration and provider reservation workflow while containment remains gated.

## Sixth checkpoint · configuration activation and rollback

Try [configuration onboarding](../README.md#configure-from-github). Stage a local file or a pinned public GitHub revision, inspect the proposed settings alongside the current snapshot and activate by preview ticket. The next dashboard start reads validated settings from local SQLite. A one-run override leaves the active settings intact. A revision-checked rollback restores the previous snapshot or defaults.

Three CLI tests covered source removal, invalid input, stale tickets, replay, stale revisions and rollback. Five loopback starts verified the embedded settings before activation, after changing the source and activating the reviewed snapshot, with a temporary override, after removing that override and after rollback. No live provider was contacted. The local configuration path was exercised in this pass. The previously tested pinned fetch uses the same validator.

The UI still uses simulated provider balances. Profile mappings are stored but do not dispatch agents. Next, apply the configured reserves to a shared synthetic capacity ledger and test concurrent claims, role routing and fallback without live spending.

## Seventh checkpoint · shared provider reservations

[Try the shared subscription scenario](../README.md#simulate-a-shared-subscription) after activating the current local example. Inspect the fallback reason, reserve, per-project usage and original policy revision on replay. The simulator serializes claims with settings changes in the same local database. Only explicitly configured role fallbacks are eligible.

Eight competing CLI processes requested 20 Codex points each. Four received claims, four were blocked and the 20-point reserve remained intact. Other tests covered a full primary pool, explicit fallback, replay without double charging, increased reserves and rollback without resetting spend. The full gate passed 22 Rust tests and one Node test.

Capacity is synthetic, with one fixed window per scenario and provider. This exercise is separate from the Git probe and the fictional UI. No live dispatch or metered spending occurred. Next, expose the simulator report in a read-only local view with clear separation from provider-reported windows and add a mid-task handoff fixture.

## Eighth checkpoint · read-only capacity dashboard

[Watch a scenario](../README.md#watch-the-scenario) while issuing CLI claims from a second terminal. The page separates used, reserved and available synthetic points. It highlights shortfalls after policy changes, shows project totals and lists the last ten allocations with their original policy revisions. Failed refreshes retain the prior report with a stale warning.

The HTTP smoke test observed two claims including a fallback, excluded a second scenario even when requested by query string, and returned 503 after rollback to unconfigured defaults. Both other server modes returned 404 for the report. SQLite testing confirmed the dashboard connection cannot claim capacity. The gate passed 23 Rust tests and two Node tests. UI behavior was tested with a simulated DOM. Physical mobile rendering remains unverified.

The report covers successful allocations only. No live provider was contacted. Next, model a mid-task handoff with a pinned checkpoint, explicit outstanding work and idempotent fallback accounting.

## Ninth checkpoint · mid-task fallback

[Run the handoff exercise](../README.md#resume-an-interrupted-unit-on-another-provider) and repeat the resume command. Compare the reported source provider, evidence, pending work and successor allocation. The capacity view identifies the source unit without exposing the checkpoint contents.

Five concurrent CLI resumes produced one new allocation and four replays. The original 90 Antigravity points remained charged and Codex received 20 points once. Separate tests rejected mismatched bases, reused successor names, changed policy revisions and conflicting checkpoint contents. An over-budget resume left balances unchanged and allowed a smaller retry. The full gate passed 26 Rust tests and two Node tests.

This is a synthetic transfer between claims. No account was contacted. References are caller-supplied labels. Next, verify a base and evidence against a disposable local repository before resuming, then expose blocked handoffs for reassessment. Keep external actions and autonomous harness execution gated.

## Tenth checkpoint · Git-backed handoff

[Try the disposable Git exercise](../README.md#check-a-git-backed-handoff). Checkpointing now pins an actual commit and a matching evidence blob. The capacity page lists pending handoffs and flags changed policy revisions for reassessment. It omits the commit ID, evidence contents and pending instructions.

Fixture tests rejected a new commit with an unchanged artifact, unstaged edits, staged changes hidden by restoring only the working file, a label-only bypass, failed or mismatched records, malformed JSON and oversized input. Rejection left the simulated balances unchanged. After restoring the artifact, a valid resume and replay charged once. The full gate passed 29 Rust tests and two Node tests.

The pass record is self-reported. This verifies the identity of one artifact at inspection time, without locking the worktree or proving that a test actually ran. No live provider was contacted. Next, bind evidence to an approved contract revision and a deterministic gate definition so that changed acceptance criteria invalidate a prior pass.

## Eleventh checkpoint · Revised acceptance checks

[Try the updated Git exercise](../README.md#check-a-git-backed-handoff). The local operator approves a versioned set of required checks for a claimed unit. Changing it immediately blocks the pending handoff even when HEAD stays the same. The capacity page flags the required refresh. The simulator retains prior pins and accepts a replacement after fresh evidence matches the new revision.

The unchanged-HEAD test preserved balances through rejection, refused partial evidence and resumed with both required checks. Separate tests rejected missing approval, duplicate checks, wrong scenarios and mismatched gate versions. Formatting, Clippy, deslop-please and the full check passed with 31 Rust tests and two Node tests.

The CLI trusts the local operator and the recorded results. No provider or agent ran. Next, compute a deterministic check directly from a committed fixture and compare it with the submitted result without executing repository code.

## Twelfth checkpoint · Independently checked configuration

[Try the local configuration gate](../README.md#verify-the-configuration-locally). Approve **builtin.config-v1** to have Grand Line validate the committed configuration at both checkpoint and resume. The checkpoint response lists independently verified checks separately from self-reported results. Validation leaves the active policy untouched.

The fixture rejected a claimed pass for a missing file, malformed settings, a 101% reserve and oversized input. Staged and unstaged drift both blocked resume without changing the scenario. Restoring the file and index allowed resume and replay. Formatting, Clippy, deslop-please and the full check passed with 32 Rust tests and two Node tests.

Only this named check runs locally. Other results remain self-reported. The checkout must be trusted and is unlocked during inspection. No agent or provider ran. Next, expose the distinction between computed and reported checks in the read-only capacity view, including older checkpoints with no verification history.

## Thirteenth checkpoint · Verification history in the dashboard

[Watch a scenario](../README.md#watch-the-scenario) between Git checkpoint and resume. Pending handoffs now show how many checks Grand Line verified locally and how many were self-reported. A changed contract hides the old totals. Older checkpoints with no stored counts show unavailable history until the operator successfully repeats the checkpoint.

A disposable database test removed the history table to simulate an upgrade. A failed recheck left history unknown. A successful repeat restored counts through an already open read-only connection without consuming capacity. Tests also covered mixed results, a revised contract, scenario isolation and dashboard rendering. Formatting, Clippy, deslop-please and the full check passed with 33 Rust tests and two Node tests.

The counts describe the checkpoint snapshot. Dashboard refreshes do not inspect the worktree. No live agents or providers ran. Next, distinguish a failed resume inspection from an untouched pending handoff without persisting raw errors or paths.

## Fourteenth checkpoint · Failed resume inspections

[Watch a pending Git handoff](../README.md#watch-the-scenario). A missing repository, changed commit or failed artifact check now flags the pending handoff across restarts. The warning is tied to the contract revision. Repeating the same failure records one marker without storing the path or diagnostic. A successful checkpoint recheck clears it. A new contract requests fresh evidence instead.

Fixture tests covered repeated missing paths, changed HEAD, staged and unstaged drift, configuration drift, rechecks and an inspected retry blocked by capacity. Rejections preserved balances and checkpoint counts. The dashboard test checked the warning text and retained historical counts. Formatting, Clippy, deslop-please and the full check passed with 34 Rust tests and two Node tests.

The dashboard reports a past inspection failure. It cannot detect a repair until another check runs. No live provider or agent ran. Next, surface a capacity-blocked transfer with its requested points and current shortfall so the operator can distinguish it from work awaiting a first attempt.

## Fifteenth checkpoint · Capacity blocked handoffs

[Try a blocked transfer](../README.md#resume-an-interrupted-unit-on-another-provider). The read-only dashboard shows the latest blocked request and recalculates available points and shortfall for each remaining provider. It distinguishes an exhausted fallback list from insufficient capacity. A successful transfer clears the block. A policy or contract change hides outdated figures.

A Git fixture retried with 90 points and saw a 25-point shortfall. Another project consumed 10 points and the same read-only connection then showed a 35-point shortfall. Tests covered label checkpoints, smaller retries, reserve protection, changed approvals and dashboard warnings. Formatting, Clippy, deslop-please and the full check passed with 35 Rust tests and two Node tests.

Points are simulated. A blocked request holds no capacity and requires a manual retry. No live provider or agent ran. Next, exercise multiple fallback providers in one handoff and test that the first eligible provider wins under concurrent retries.

## Sixteenth checkpoint · Retry preview across providers

[Try the fallback exercise](../README.md#resume-an-interrupted-unit-on-another-provider). Blocked handoffs show the request sizes each later provider would receive in policy order. The preview skips providers whose entire range is covered by earlier options. A stale report or failed Git inspection hides the preview.

A disposable Git fixture exercised four fallback providers and a competing project claim. Ten repeated runs each launched five CLI processes retrying the same 40-point transfer. OpenCode won at its exact available limit in every run, with one charge and four replays. Dashboard tests covered overlapping ranges, a single-point range, exhausted capacity and recovery after a failed refresh. Formatting, Clippy, deslop-please and the full check passed with 36 Rust tests and two Node tests.

The preview uses synthetic balances and does not reserve capacity. No agent or provider ran. Next, test two distinct handoffs competing for the same last available fallback points and confirm the second uses the next eligible provider or stays blocked.

## Seventeenth checkpoint · Competing projects and fallback history

[Inspect the latest claims](../README.md#watch-the-scenario). Successful fallbacks now save each skipped provider’s available and reserved points in the allocation transaction. The dashboard and CLI replay show those original figures even after policy changes. Older allocations with missing history remain unknown.

Twenty runs each exercised two projects competing for the last 20 unreserved Codex points with and without a later provider. Exactly one project received Codex each time. The other received OpenCode when permitted or remained pending with a 20-point shortfall. A separate upgrade fixture replayed an old claim without spending again. Formatting, Clippy, deslop-please and the full check passed with 38 Rust tests and two Node tests.

These local SQLite tests exercise simulated quotas and do not establish scheduling fairness. No agent or provider ran. Next, add an explicit reassessment path for pending handoffs after a routing policy change, preserving the original claim and requiring fresh evidence checks before transfer.

## Eighteenth checkpoint · Reassess a pending handoff

[Try the reassessment commands](../README.md#reassess-a-handoff-after-a-policy-change). The local operator can approve a changed policy for one pending Git or label handoff. The dashboard retains the original revision alongside the reassessed policy. Only the successor spends points under the new routing order.

Disposable fixtures rejected stale policy and contract approvals, missing fallback routes, changed Git evidence before and after reassessment, and approval after completion. Repeated approval preserved current shortfalls. A successful transfer used the new provider order and replayed after another policy change. Formatting, Clippy, deslop-please and the full check passed with 41 Rust tests and two Node tests.

The local CLI remains trusted and the dashboard is read-only. This workflow uses simulated capacity and launched no agents. Next, preview the changed provider order and current reserves before approving reassessment, including cases where the source is absent.

## Nineteenth checkpoint · Preview a changed routing policy

[Review a pending transfer](../README.md#reassess-a-handoff-after-a-policy-change). The dashboard and CLI status show the active policy’s fallback order after the original provider, with current available and reserved points. The preview and approval command share route selection. Missing roles, removed sources and exhausted route lists each have a distinct explanation.

A read-only connection saw a second project consume 80 Codex points while the 20-point reserve stayed intact. Reviewing the preview left resume blocked until explicit approval. Tests covered a missing source, missing role, no later provider, successful approval and hiding the preview on a stale connection. Formatting, Clippy, deslop-please and the full check passed with 42 Rust tests and two Node tests.

The preview neither reserves capacity nor checks the worktree. No live agents or providers ran. Next, connect the local workflow to machine readiness by showing cached native CLI probe results alongside the simulated provider balances, with explicit unknown and stale states.

## Twentieth checkpoint · Cached CLI checks

[Check local CLI availability](../README.md#check-local-cli-availability). The optional **doctor --save** command updates the workspace cache in one transaction. The capacity dashboard shows Git and configured provider checks with timestamps. Unknown, failed, unavailable, timed-out and stale results are distinct. Each command uses the existing supervisor with a five-second timeout.

A disposable PATH fixture checked the agy mapping, failed and absent commands, suppressed output, unchanged balances and read-only refresh without process launches. Tests also covered expiry, future timestamps, disconnect and recovery. Formatting, Clippy, deslop-please and the full check passed with 43 Rust tests and two Node tests.

The 15-minute expiry is a prototype default. Checks use trusted local executables. The fixture did not invoke real provider CLIs or test credentials. Next, show the same cached status in reassessment previews so that an unavailable fallback can be spotted before approval without changing simulated routing.

## Twenty-first checkpoint · CLI checks in routing previews

[Refresh one tool](../README.md#check-local-cli-availability) with **cargo run -- doctor --save codex**. Reassessment and retry previews show each candidate’s cached version check in routing order. The dashboard hides previews during a disconnect. Refreshing one provider leaves all other timestamps and results unchanged.

A disposable PATH fixture verified the Antigravity alias, rejection of unlisted executables and paths, one-time checks without cache writes, and independent updates. A failed version check left the simulated transfer available. Dashboard tests covered missing, failed, unknown, expired and timed-out checks. Formatting, Clippy, deslop-please and the full check passed with 44 Rust tests and two Node tests.

These checks are advisory and do not establish login or quota. No live provider ran. Next, extend local machine visibility with a read-only host resource snapshot that reports unavailable metrics explicitly and avoids persisting samples.

## Twenty-second checkpoint · Local host resources

[Inspect the server](../README.md#inspect-local-host-resources) with **cargo run -- host** or the capacity dashboard. Linux reports aggregate CPU utilization, available memory and working filesystem space. Sampling runs on request, keeps one CPU baseline in memory and leaves SQLite untouched. A dashboard disconnect clears the readings.

A local CLI run returned all three metrics. A disposable workspace stayed empty after the command. Tests covered guest and wait accounting, counter regression, missing data, long gaps, invalid units, zero readings and reconnects. Changes to host readings alone preserved the existing project list. Formatting, Clippy, deslop-please and the full check passed with 48 Rust tests and two Node tests.

Other operating systems report unavailable. Linux host figures may exceed a container’s limits. No provider or agent ran. Next, measure the control plane’s own resident memory and write activity separately from host totals without retaining a sample log.

## Twenty-third checkpoint · Grand Line process footprint

[Inspect process counters](../README.md#inspect-local-host-resources) alongside the Linux host readings. The capacity view separates current and peak resident memory, cumulative storage writes and average bytes per second. Baselines remain in memory. A disconnected dashboard clears the readings.

A Cargo launch showed earlier build writes in the raw counter. The same binary launched directly reported zero. Subtracting the first successful sample excluded that activity. Tests covered the launch offset, irregular intervals, resets, stale and missing samples, zero writes, unit formatting and disconnect recovery. Formatting, Clippy, deslop-please and the full check passed with 51 Rust tests and two Node tests.

This measures one process from its first sample. Startup writes and other CLI processes are outside that window. The one-shot CLI run is not a server benchmark. No agent or provider ran. Next, measure repeated read-only reports against a disposable populated workspace and check whether polling changes the database or grows process memory.

## Twenty-fourth checkpoint · Read-only polling benchmark

[Run the benchmark](../README.md#benchmark-dashboard-polling) with **just bench-poll**. The capacity report now reuses five prepared SQLite statements on the same connection. It still reads fresh data on each request.

In three local release runs per variant, each with 1,000 reports over 30 projects and 30 pending handoffs, median generation time ranged from 201–204 µs before caching and measured 135 µs in each optimized run. The optimized p95 ranged from 138–175 µs. Process writes measured zero bytes in all six runs. Database contents and modification time stayed unchanged. Resident memory rose 28 KiB before caching and 36 KiB with caching. Both variants had identical midpoint and final readings within each run.

Formatting, Clippy, deslop-please and the full check passed with 52 Rust tests and two Node tests. These figures cover the report builder in an isolated test process. They exclude HTTP, browser rendering, workers and long-term idle behavior. No providers ran. Next, exercise concurrent changes during repeated reads and verify each report shows consistent balances, claims and pending handoffs.

## Twenty-fifth checkpoint · Handoff triage during transfers

[Watch the scenario](../README.md#watch-the-scenario) and select **Needs attention only** to isolate flagged handoffs. The summary counts a handoff with several problems once. Filtering uses the displayed snapshot, preserves the selection on refresh and labels disconnected counts as last known.

Ten repeated runs each checked 61 reports from a read-only connection while a separate writer attempted 30 transfers. Twenty succeeded and ten stayed blocked at the reserve. The tests checked provider balances, project totals, recent claims, pending units and shortfalls together. Formatting, Clippy, deslop-please and the full check passed with 53 Rust tests and two Node tests.

This exercises a single SQLite workspace and simulated transfers. The filter was tested with a local DOM fixture. No agent or provider ran. Next, add a read-only project focus across pending work, usage and recent allocations while keeping shared provider balances visible.

## Twenty-sixth checkpoint · Persistent walkthrough state

A separate SQLite walkthrough now seeds three fictional projects through the Rust capacity allocator. Each project has its own revision, pause state and decision history. A decision and its activity record commit together. The report reads project state and capacity in one transaction.

The two-connection test rejected conflicting answers and invalid choices, preserved independent decisions across restart and reopened a decision without repeating the original allocations. Formatting, Clippy, deslop-please and the full check passed with 54 Rust tests and two Node tests.

This checkpoint adds the backend only. No harness or provider ran. Next, connect the interactive workspace to these actions and surface progress and evidence in the board and graph.

## Twenty-seventh checkpoint · One local dashboard

Run **just walkthrough** and open [the local dashboard](http://127.0.0.1:4783/). Choose a project, switch between Board and Log Pose, inspect sample inputs and make a decision. Pause, resume and reopen update only the walkthrough database. Refresh reads live host counters and simulated allocations. The dashboard accepts bounded JSON commands from its own browser origin and checks the project revision.

Formatting, Clippy, deslop-please and **just check** passed with 55 Rust and two Node tests. **just walkthrough-test** passed in headless Chromium. It exercised a stale second tab, offline controls, restart, reopen and pause/resume, and checked for page overflow at 320, 390, 768, 1024 and 1440 pixels. No physical Android device was tested.

The graph uses sample inputs and verification is pending. A saved choice records intent only. Next, run deterministic local checks tied to the answer and invalidate them on revision changes.

## Twenty-eighth checkpoint · Decision evidence

Choosing an option now runs two small Rust checks against fictional inputs. Atlas searches trail names, Relay calculates retry delays and Prism measures available preview width. Each card reports the outcome and the project shows the criterion and observation. Choose Prefix index on Atlas to see a failure, reopen it and choose Full text to see both cases pass.

The decision, result and activity commit together. Evidence must match the chosen revision, option, current sample contract and recomputed result. Pause preserves the answer. Reopening clears current evidence. Older decisions without evidence require a fresh choice.

Formatting, Clippy, deslop-please and **just check** passed with 56 Rust and two Node tests. The new Rust test covers all six options, invalidated criteria and damaged results. **just walkthrough-test** confirmed the failed check survived restart and disappeared after reopening, and both checks passed after choosing the alternative. These checks establish behavior on sample inputs only. Next, rank unresolved decisions and distinguish new changes from older activity.

## Twenty-ninth checkpoint · Catching up across projects

The Inbox prioritizes failed or missing evidence ahead of unanswered choices. Paused work remains visible on its card. Project cards show their latest event and counts since the last explicit **Mark as read**. Reading a project never changes its revision, resolves a decision or adds activity. The local SQLite workspace shares reading positions across browser tabs after refresh.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. A 36-update case kept accurate counts beyond the 32-event snapshot, rejected a stale read and preserved the other project. **just walkthrough-test** confirmed an unresolved failure remained first after marking it read and reloading. At 320 pixels the Inbox shortcut and keyboard selection moved focus to the expected sections.

Counts include the user's own decisions. Live changes still require Refresh. Next, keep open tabs current without replacing active controls or silently changing a decision under review.

## Thirtieth checkpoint · Live changes during review

Visible tabs request the local snapshot every five seconds. A newer revision updates the fleet, keeps the older decision and evidence open, and disables changes until **Review latest** or a refresh. Opening another project also loads its current state. A foreground action cancels a pending background request. Failed refreshes disable writes and recovery never resends a decision.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. **just walkthrough-test** passed repeatedly in headless Chromium with controlled time, two tabs, a delayed response, simulated visibility changes and a real server restart. The test observed unchanged SQLite bytes and modification time across 25 state requests. That observation covers the demo database file only.

A fresh demo directory can reuse revision numbers. Next, scope browser submissions to the workspace that supplied their revision.

## Thirty-first checkpoint · Separate demo workspaces

Each new demo database generates a persistent random identifier. The server checks the identifier and sample contract version alongside the project revision in the write transaction. A tab connected to another workspace keeps its previous view read-only and offers **Reload walkthrough**.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. **just walkthrough-test** switched the server between two directories with Atlas at revision one. A submission from the original tab left the second database untouched. Background refresh detected the return to the original workspace. Restarting in the same directory preserved decisions.

The identifier protects against accidental cross-workspace writes. A database copy inherits the identifier. The demo remains loopback-only. Next, make a fresh walkthrough easier to launch without replacing a saved run.

## Thirty-second checkpoint · A fresh session

**just walkthrough-scratch** uses an in-memory SQLite workspace. Reloading the page keeps the current answers until the server stops. **just walkthrough** still resumes the saved database. The dashboard and startup line identify the storage mode.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. Both recipes resolved to the expected commands in a dry run. **just walkthrough-test** launched the compiled binary in both modes, saved a temporary decision, reloaded the page, restarted into an empty session and verified the original SQLite file was byte-for-byte unchanged. Resuming the saved run restored Atlas at revision five.

Temporary work ends with the process. The modes share one loopback port so only one runs at a time. Next, explain routing and reserves at the project level using the allocator’s saved evidence.

## Thirty-third checkpoint · Where the points went

Expand the allocation below a project name to inspect its recorded role, policy revision and provider. Prism requested 15 points when Antigravity had five free and ten reserved. Its saved fallback shows why Codex took the claim. Each provider lists the projects using its points and links to their current decisions.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. **just walkthrough-test** inspected Prism’s fallback at 320 pixels, kept its disclosure open while switching to Log Pose, followed the usage link to Atlas and checked the primary provider.

The numbers come from the Rust demo allocator. They describe fictional claims at setup, with no live subscription polling or billing. Next, connect the graph to the actual decision and check dependencies.

## Thirty-fourth checkpoint · Inspectable dependencies

Board and Log Pose now show the same five nodes from Rust. A prototype feeds a decision, two checks depend on it, and the result depends on both. Select a node for its prerequisites, downstream work and observation. In Atlas, choose Prefix index and select Sample result to identify the failed search. Reopen the decision and both checks return to waiting.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. Rust checks cover dependency ordering, missing evidence and the correct blocker for each project. **just walkthrough-test** verified the failing observation, preserved the inspected node when switching views, cleared its details on reopening and confirmed the passing revision. The desktop graph was also inspected in a Chromium screenshot.

The graph projects the fixed local workflow. General graph editing and distributed worker scheduling remain outside this demo. Next, check the whole dashboard at phone and desktop widths and reduce friction in the return flow.

## Thirty-fifth checkpoint · Returning to a decision on a phone

Opening a project now aligns its title with the top of the screen. Decisions and results precede graph details. Narrow screens have shortcuts back to the fleet and Inbox. Refresh retains an accessible name when presented as an icon.

Chromium screenshots at 390 and 1280 pixels exposed a wrapped toolbar and choices pushed below the desktop viewport. A 320-pixel Inbox visit could hide the project heading above the viewport. After the changes, the desktop showed both choices and a 320 × 640 Atlas review showed the title, checks and reopen control together. **just walkthrough-test** now checks those bounds for Relay at 320 × 720 and verifies shortcut focus. Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests.

This is viewport and keyboard evidence. Physical Android testing and timed user triage remain open. Next, clarify update age across sessions and show when displayed data may be stale.

## Thirty-sixth checkpoint · Last change and last sync

Cards show the age of the latest project event relative to the server's sample time. The dashboard reports the last successful sync separately. If the server disconnects, the last sync is marked stale and cards show absolute event dates in the browser's time zone. Refreshing never resets the event time.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. **just walkthrough-test** advanced one response's sample time by five minutes while leaving the project unchanged. The card aged without replacing its timestamp or moving keyboard focus. A real disconnect showed the stale label and absolute dates, followed by recovery after restart.

Activity can include a pause or resume. It is distinct from passing evidence. Next, help returning users see the changes behind an unread count even after busier projects fill the recent activity list.

## Thirty-seventh checkpoint · Project history

Open **History** in a project to page through its changes ten at a time. Unread markers reflect the position at opening. Earlier decisions show their recorded result when the evidence matches the current sample contract. Opening history does not mark changes read. History queries use the project and revision index and leave the normal dashboard snapshot size unchanged.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. Rust recovered all 37 ordered revisions beyond the fleet feed, rejected invalid cursors and withheld damaged and expired evidence. **just walkthrough-test** opened Atlas at r15 on a 320-pixel viewport, advanced the project to r16 during review and navigated both ways without shifting pages. Escape restored focus and r16 remained unread.

Each query is bounded but the saved database retains its history. The fixed local sample still has no real worker execution. Next, bring more local host diagnostics into the dashboard without launching any harness.

## Thirty-eighth checkpoint · Host and server measurements

Select **Local host** for machine CPU, available memory and disk, followed by Grand Line resident memory, peak resident memory, storage writes and write rate. The figures come from the Rust host monitor. Unsupported or incomplete samples show as unavailable. A disconnect labels the last readings stale.

**just bench-walkthrough** ran a release server in a temporary directory on Linux. After warmup, the server consumed zero measurable CPU ticks over five idle seconds at 100 ticks per second. During 1,000 sequential loopback snapshot requests, median latency was 1.66 ms, p95 was 42.20 ms and p99 was 42.45 ms including Node fetch and JSON parsing. The final resident and peak readings were 6,684,672 bytes. The server recorded zero additional write bytes and the database bytes and modification time stayed unchanged. This single-host run excludes browsers, builds and agents. It does not establish a production resource ceiling.

Formatting, Clippy, deslop-please and **just check** passed with 57 Rust and two Node tests. **just walkthrough-test** verified missing versus zero metrics, the 320-pixel dialog and stale readings across a disconnect and recovery. Next, measure warm dashboard opening separately from API latency and investigate the slower responses.

## Thirty-ninth checkpoint · Warm dashboard opening

A local probe saw response headers arrive promptly while the body sometimes followed about 41 ms later on a reused connection. Static files showed the same pattern. The loopback server now lets tiny_http format each bounded response in memory and writes its headers and body together.

**just bench-browser** uses release mode and headless Chromium. It excludes one warmup per viewport and measures navigation to an animation frame after three project links, three Inbox rows and two enabled choices exist. Across 20 opens per width the original p95 was 156.2 ms at 390 pixels and 156.9 ms at 1280. The final run measured 39.0 ms and 39.2 ms. These are local browser timings, excluding startup and physical phone hardware.

**just bench-walkthrough** measured 0.25 ms median, 0.46 ms p95 and 0.68 ms p99 for 1,000 sequential snapshot fetches including JSON parsing. Peak server RSS was 6,971,392 bytes with zero additional process write bytes. A new test checked response boundaries and headers for JavaScript, a missing route and JSON on one connection. Formatting, Clippy, deslop-please, **just check** (58 Rust and two Node tests) and **just walkthrough-test** passed.

Next, verify that a larger history and concurrent clients preserve responsiveness and low idle write volume.

## Fortieth checkpoint · A busy project with an old decision

The latest decision lookup now has a partial SQLite index covering only chosen answers. **just bench-history** seeds one local answer followed by 20,000 pause and resume events in a single fixture transaction. It restarts the release server and runs five snapshot readers alongside five project history readers, each making 25 sequential requests.

The original p95 for this mixed workload was 12.15 ms. Two runs with the index measured 3.37 and 3.28 ms. The index added 4,096 bytes to this particular fixture. The server reported zero additional storage write bytes during the read workload. Tests confirmed unchanged database bytes and modification time, the correct history cursor and current evidence for the original answer at r2. Formatting, Clippy, deslop-please, **just check** (58 Rust and two Node tests) and **just walkthrough-test** passed.

The benchmark uses ten HTTP readers on one machine. It excludes fixture writes, real agent sessions and browser rendering. Next, exercise competing writes and interrupted commits against the same durable walkthrough.

## Forty-first checkpoint · Interrupted decisions

An unavailable workspace write used to return the same HTTP conflict as a stale revision. A trigger rejecting an activity insert reproduced that error. Storage failures now return 503 without database details. A lost answer response disables writes until refresh, identifies the affected project and points to its history. The browser never resends the action automatically.

Formatting, Clippy, deslop-please and **just check** passed with 59 Rust and two Node tests. The new Rust test starts two independent SQLite writers together and verifies the one surviving answer and evidence. **just walkthrough-test** passed both Chromium and process recovery tests. A separate reader held the old snapshot while a pending writer blocked new readers. Killing the test server then restarting restored the original snapshot. After two competing HTTP answers another kill and restart retained one answer, one check record and the same provider allocations. SQLite integrity checks passed. Chromium dropped a successful response and confirmed only one submission reached the server.

This covers process interruption in the local rollback journal configuration. Power failure, filesystem damage and remote operations remain untested. Next, strengthen recovery guidance when diagnostics are needed on a narrow screen.

## Forty-second checkpoint · Recovery at the decision

In a 320-pixel Chromium viewport, the lost-response warning originally sat 492 pixels above the visible area while the affected project stayed in view. The project now shows the warning and a connection check alongside its controls. After reconnection the dashboard compares the request with the next recorded revision, or checks the reading position for a read acknowledgement. If the event is outside the recent feed, it points to the relevant history revision.

Formatting, Clippy, deslop-please and **just check** passed with 59 Rust and two Node tests. **just walkthrough-test** passed the phone and process recovery cases. Chromium verified the warning was on screen, a matching resume, a request that never arrived, a different winner, a saved reading position and exactly four submissions for four clicks.

A matching result shows the requested state was recorded. It cannot attribute identical choices to a particular tab. Pending comparisons live in the current page and disappear on reload. The underlying project history survives in saved mode. Next, verify a returning user can restore a preferred Board or Log Pose layout across browsers without storing UI changes on every poll.

## Forty-third checkpoint · Shared start view

**Save start view** stores a project and Board or Log Pose layout in the demo database. A direct project link takes precedence on open. Existing tabs keep their current review and show the updated default below the controls. Only explicit saves change the preference. The version is independent of project revisions, activity, unread counts and capacity.

Formatting, Clippy, deslop-please and **just check** passed with 60 Rust and two Node tests. **just walkthrough-test** passed both Chromium cases and the process recovery case. A 320-pixel browser saved Prism in Log Pose. A competing tab failed to replace it using an old version. A desktop tab kept Atlas and its expanded evidence open, then loaded Prism after a restart. A direct Relay link kept Log Pose and scratch mode returned to Atlas in Board.

The shared preference covers this local workspace only. Network pairing and native clients remain outside the walkthrough. Next, check the repeatability of the launch instructions from a clean export and remove any dependency on the developer checkout.

## Forty-fourth checkpoint · Standalone launch and concurrent tests

The compiled walkthrough embeds the UI and demo settings. Use **walkthrough --port 0** for an available loopback port or **walkthrough --help** for options. Test servers choose independent ports and reuse them on restart. Each server checks the Host and action Origin against its own address.

Built offline with cached dependencies on x86-64 Linux. Both documented launch commands worked from a clean source export. A copied release executable in an empty working directory with spaces and an empty environment served the assets, saved an Atlas decision and restored it after restart. Scratch mode left no database. All six browser, recovery and benchmark cases ran concurrently while a scratch dashboard on 4783 kept its original workspace and projects. Formatting, Clippy, deslop-please and **just check** passed with 61 Rust and two Node tests. **just walkthrough-test** passed both browser cases and recovery.

The binary still needs compatible system libraries. Other operating systems remain untested. Next, check how quickly a returning user can distinguish new evidence from changes in activity across projects.

## Forty-fifth checkpoint · Result age across projects

Fleet cards keep the current check outcome visible while paused. **New result** counts a project once when its current validated decision is newer than its read marker. **Mark as read** changes that label to **Last result**. Pausing and resuming update the activity age independently. Reopening removes the old result from the count and keeps it in history.

A 320-pixel Chromium test reproduced a hidden failed check before the change. After restart it now distinguishes a paused failure, a previously read pass with newer activity and a reopened decision. Formatting, Clippy, deslop-please, **just check** (61 Rust and two Node tests) and **just walkthrough-test** (three Chromium cases and recovery) passed. **just bench-history** preserved a fixed decision timestamp through 20,000 subsequent events. The 250 mixed requests had a 3.44 ms p95 in one run with zero measured server write bytes.

The count covers current sample results only. Human triage speed remains unmeasured. Next, check keyboard and screen reader navigation through the return workflow, including attention changes in another tab.

## Forty-sixth checkpoint · Keyboard review and reconnect

Keyboard focus follows the same event when activity moves. If another tab resolves the focused inbox item, focus moves to the next available item or the empty inbox. A disabled action directs focus to the reconnect or revision control, which names the reason through its accessible description. Refresh returns focus to its button. A submitted decision brings the project and its evidence back into view.

The new 320 × 568 Chromium test first reproduced the jump from the inbox to the page header. It now passes through cross-tab resolution, server shutdown and reconnect, a stale decision, history, sample inputs, Log Pose blockers, refresh, reopening and a passing choice using only the keyboard in the reviewing tab. Eight additional consecutive runs passed. Formatting, Clippy, deslop-please, **just check** (61 Rust and two Node tests) and **just walkthrough-test** (four Chromium cases and recovery) passed.

Browser role and focus checks do not verify speech output or physical device interaction. Next, inspect how the project and graph read in the browser accessibility tree, including changing evidence and the keyboard reading order.

## Forty-seventh checkpoint · Project links and graph descriptions

Direct links such as **/#Prism** focus the requested project when the page opens. The focused region describes the current criterion or its result. Board and Log Pose have project-specific group names, and each dependent node describes its prerequisites and blockers. The decorative arrow stays out of the Decision button name.

A direct link initially left focus on the document. The new browser test verifies focus and queries Chromium's accessibility tree at 390 and 1280 pixels. It checks the 180-pixel failure, the blocked result, removal of the old outcome on reopen and the passing overlay choice. Formatting, Clippy, deslop-please, **just check** (61 Rust and two Node tests) and **just walkthrough-test** (five Chromium cases and recovery) passed.

Speech output and other browser engines remain untested. Next, verify a complete cold return to a saved workspace with mixed project states and give testers a repeatable way to evaluate triage.

## Forty-eighth checkpoint · Cold return exercise

Run **just catch-up** and follow the [two-minute exercise](../README.md#try-a-two-minute-catch-up). The first launch applies the regular Rust actions inside one initialization transaction. It creates a failed check, a passing check and recent activity without a result. Later launches resume the separate saved workspace. The default and scratch launches retain their original behavior.

Two launches from a clean offline export with cached dependencies opened the same workspace and created only the catch-up database. A 390-pixel Chromium session followed the first inbox entry to a graph blocker, corrected Relay and marked it read. After forced server shutdown, a fresh desktop session found both checks passing at r4 and only Atlas in the inbox. The standard database remained byte-identical. Formatting, Clippy, deslop-please, **just check** (61 Rust and two Node tests) and **just walkthrough-test** (six Chromium cases and recovery) passed.

The initial events use actual setup timestamps, so they can share the same second. These are three synthetic projects. The two-minute target still needs human evaluation. Next, check that saved evidence and history stay consistent when a correction is reopened during a second review.

## Forty-ninth checkpoint · Compare decision evidence during a second review

**History** keeps its original revision while reporting a newer project state, lost connection or workspace change in the dialog. Expand a decision outcome to compare the exact criteria and observations with a later correction. A failed page request keeps the previous rows and expanded evidence in place. **Retry** repeats only the history read. On short screens the whole dialog scrolls.

A two-browser test first reproduced missing revision feedback inside the dialog. The reader now keeps r2 open through a second review at r3 and r4, disconnect, restart and workspace replacement. Tests cover interrupted initial and subsequent page reads. At 320 × 256 the original event viewport was three pixels tall. The same sample now uses a 298-pixel list inside the scrolling dialog. Evidence and controls were reachable at 320 × 256 and 568 × 320. Formatting, Clippy, deslop-please, **just check** (61 Rust and two Node tests) and **just walkthrough-test** (seven Chromium cases and recovery) passed.

The revision notice relies on the visible tab's five-second refresh. Older evidence uses the active sample contract and can be unavailable after a contract change. Next, verify recovery when an unconfirmed action has left the recent activity window.

## Fiftieth checkpoint · Lost replies after a busy interval

A reconnect checks the revision immediately after an unconfirmed action. If that event has left recent activity, a read of the project's history retrieves it. The browser checks the workspace and revision before reporting a match or a different outcome. The result stays in the open page. A failed lookup can be retried with **Refresh**. Automatic polling does not repeat a failed lookup or replay a command.

A Chromium test dropped the response to Atlas r2, replaced that choice at r4 and added 32 unrelated events. The old dashboard could not compare the original request. The updated page reported the exact r2 match with one history read, while displaying the passing choice at r4 after refresh. A second case rejected history from a different workspace, then found the competing action on explicit refresh. Formatting, Clippy, deslop-please, **just check** (61 Rust and two Node tests) and **just walkthrough-test** (eight Chromium cases and recovery) passed.

Matching outcomes cannot identify which tab submitted an identical command. Closing or reloading the page loses the pending comparison. Next, test recovery across a page reload without storing project contents or replaying actions.

## Fifty-first checkpoint · Interrupted saves across reload

Saved modes record a pending comparison in session storage before sending an action. It is specific to the workspace, sample contract and project. A reload in the same tab compares the request against the saved state. A confirmed reply, dismissal or subsequent action for that project clears or replaces the comparison. The recovery path issues reads only.

Chromium reloaded after the server committed but before the reply arrived. The page recovered the match with no duplicate POST. A new tab showed no warning. Acting on Atlas in the catch-up workspace left the standard workspace comparison intact. A blocked request remained unrecorded after reload. Scratch mode wrote no pending entry and denying session storage still allowed decisions and in-page recovery. Instrumenting the browser Storage API counted zero mutations in 12 polls and one set plus one removal for a confirmed action. Formatting, Clippy, deslop-please, **just check** (61 Rust and two Node tests) and **just walkthrough-test** (ten Chromium cases and recovery) passed.

Session storage is best effort. A new port or cleared session can lose the comparison. Saved history remains in SQLite. Next, check the first-time launch and error states when the dashboard cannot reach its server at all.

## Fifty-second checkpoint · First connection

Until the first workspace snapshot arrives, the walkthrough hides empty projects and keeps the inbox and host controls disabled. A failed connection explains the automatic five-second checks and leaves **Refresh** available. The page also gives reload instructions when its script cannot start.

A 320-pixel browser first reproduced an active inbox with no data. It then recovered a direct Relay link after an interrupted request, a 503 and an incomplete response. It issued only GET requests and reported no browser errors. A separate run with JavaScript disabled verified the static guidance. Formatting, Clippy, deslop-please, **just check** (61 Rust and two Node tests) and **just walkthrough-test** (12 Chromium cases and recovery) passed.

Recovery requires the page assets to have loaded. If the server was down before navigation, reopen the printed address after starting it. Next, bring the existing Rust reservation workflow into the dashboard with explicit demo-only scope.

## Fifty-third checkpoint · Adjust provider reserves

**Provider capacity → Adjust reserve** previews the free balance for either synthetic provider. The Rust settings workflow applies the change inside the walkthrough transaction. It checks the workspace, policy revision and unspent points. Existing allocations, fallback reasons, evidence, read positions and project activity retain their original values. A stale editor keeps its draft visible and asks for a policy reload. After a lost reply, the dashboard compares the requested reserve with the current balance without repeating the command.

Tests covered zero and maximum reserves, malformed and mixed actions, unavailable providers, two SQLite clients, two browser sessions, restart and both outcomes of a lost reply. A 320-pixel preview fit the dialog. The embedded script crossed 32 KiB and triggered chunked responses. The server now keeps a content length for its buffered responses, and the persistent connection test passed. Formatting, Clippy, deslop-please, **just check** (62 Rust and two Node tests) and **just walkthrough-test** (14 Chromium cases and recovery) passed.

The balances are illustrative. No provider was contacted and existing work is never moved. A match after reconnect cannot establish which tab saved the value. Next, expose the effect of reserves on future routing through the same local allocation rules without actually claiming work.

## Fifty-fourth checkpoint · Preview worker routing

**Adjust reserve → Preview worker routing** runs a read-only check for an implementation task of 1–100 simulated points. The draft uses the same Rust provider selection and reserve bounds as the allocator. **Check route** shows the primary, a fallback or why no provider fits. Changing an input clears the result. The browser discards late replies and rejects mismatched workspaces or policies.

Six Rust cases compared preview outcomes and skipped providers with actual simulated claims, including exact boundaries. Chromium verified four explicit checks with no background routing requests, no POSTs and unchanged SQLite bytes and modification time. A 320 × 568 screenshot initially showed the answer below the fold. The result now scrolls into view while the check button retains focus. Formatting, Clippy, deslop-please, **just check** (63 Rust and two Node tests) and **just walkthrough-test** (16 Chromium cases and recovery) passed.

The preview covers a single hypothetical task. It does not reserve funds or predict live quota availability. Next, evaluate the return workflow as a whole with mixed results, saved reservations, a project correction and a clean browser after restart.

## Fifty-fifth checkpoint · One return workflow across restart

The fleet shows a failed observation directly on the project card. The inbox puts the observed outcome beside the requirement. A project with activity and no valid result says so explicitly. New results and unread activity have separate labels. Reviewed the initial catch-up at 390 and 1280 pixels. All three outcomes fit the first 390 × 800 viewport. Extra scroll padding keeps the keyboard focus outline inside the phone viewport.

The combined browser test now follows Relay's 95-second delay to its graph blocker, fixes the decision, marks it read, saves Relay in Log Pose, previews a blocked 15-point worker and reserves 71 Codex points. After forced termination and restart, a fresh desktop browser opened the saved graph, showed 14 Codex points free, kept only Atlas in the inbox and retained both Relay outcomes in History. No claim changed. The standard database stayed byte-identical. Formatting, Clippy, deslop-please, **just check** (63 Rust and two Node tests) and **just walkthrough-test** (16 Chromium cases and recovery) passed.

This exercises two browser contexts on one host. It does not measure human catch-up time or test Android hardware. Next, check whether background tabs and idle visible dashboards incur unnecessary CPU, data transfer or storage writes during longer sessions.

## Fifty-sixth checkpoint · Idle dashboard cost

Visible tabs send the last snapshot version on five-second background reads. When the version matches, the server returns host measurements and time without recomputing or resending project data. The version combines a connection identifier, local SQLite change count and external data version. Restart, local and external commits invalidate it. Manual refresh and reconnect request full state. A mismatched partial reply disables actions until a full refresh succeeds.

**just bench-browser** measured 12 visible polls over one minute of catch-up. Response bodies fell from 55,938 to 3,888 bytes, a 93% reduction excluding headers. The repeat also measured 3,888 bytes. Only the host label and timestamps changed in the DOM. SQLite bytes and modification time were unchanged. Both server write and CPU tick deltas were zero at 100 ticks per second. Final server RSS was 7,065,600 bytes on the repeat. This excludes Chromium and the machine's other processes. Warm navigation p95 was 32.6 ms at 390 pixels and 39.2 ms at 1280. **just bench-walkthrough** and **just bench-history** passed. Formatting, Clippy, deslop-please, **just check** (63 Rust and two Node tests) and **just walkthrough-test** (17 Chromium and two recovery cases) passed.

A one-minute sample cannot establish steady memory use over hours. Next, exercise longer open sessions with visible and hidden tabs and check resource drift during repeated state changes.

## Fifty-seventh checkpoint · Open sessions

**just soak-browser** exercised two Chromium pages for ten minutes with 20 changes in Atlas while both inspected the blocked Relay result. The desktop made 120 state reads and the phone-sized tab made 20, all while visible. On both pages each minute from one through ten showed 445 DOM nodes and 58 listeners. After forced garbage collection the final JS heaps were 1,999,488 and 2,002,996 bytes. Server RSS moved from 7,110,656 bytes at minute one to 7,188,480 at minute ten. CPU time advanced 0.07 seconds. Linux attributed 819,200 bytes of writes to the process while SQLite stayed at 139,264 bytes. Restart preserved the final revision, other projects and capacity.

Two disposable 100-action trials per SQLite journal mode measured 40,960 process write bytes per action with rollback and about 16,466 with WAL. The WAL trial left 1,478,896 bytes including sidecars versus 139,264 for rollback. Keep rollback for now. Revisit WAL checkpoint limits and the pending-writer crash test before sustained automated writes. Process counters cannot establish physical SSD wear. The visibility events are synthetic and Chromium heap measurements exclude browser process overhead.

## Fifty-eighth checkpoint · Inspect a recent revision

**Recent changes** keeps the project link and adds **Inspect** for the exact revision. History opens with that revision’s saved checks expanded and shows the current project status separately. On a 320-pixel viewport a reader inspected Relay’s failed r2 after a passing r4, saw another tab pause it at r5, then returned by keyboard to the same change. Prism’s evidence remained open and Relay’s unread count included every update.

Formatting, Clippy, deslop-please, **just check** (63 Rust and two Node tests) and **just walkthrough-test** (18 browser and two recovery tests) passed. The ten-minute run above preceded the new controls. **just soak-browser 1** passed on the updated release build with 460 nodes and 63 listeners per page after two changes. Next, verify keyboard return after the inspected item leaves the five most recent changes and check small-screen layout under long revision numbers.

## Fifty-ninth checkpoint · Decision history

Open **History** and switch on **Decisions only**. Rust selects up to ten choices per page under the same revision limit and evidence checks as full history. New changes stay outside the review. Turning the filter off returns to the first full page at the original revision. Nothing is marked read.

At 320 pixels wide Chromium kept the selected evidence open after the activity rolled out of the five visible changes and returned focus to **Recent changes** on close. Filter tests covered no decisions, multiple pages, failed loads and retry, a newer choice arriving mid-review, and unchanged unread counts. A separate disposable Relay session showed r2 under r20002 with no horizontal overflow at 320×568 or 568×320. Small screens still require vertical scrolling for expanded evidence.

Formatting, Clippy, deslop-please, **just check** (64 Rust and two Node tests), **just walkthrough-test** (19 Chromium and two recovery tests) and **just bench-history** passed. The final release run mixed 250 requests across ten readers. Filtered requests found r2 across 20,000 subsequent changes in one page. Overall p95 was 4.01 ms with zero measured server writes. Next, measure sustained resource use on the integrated build and verify that cross-tab changes cannot silently replace a pinned review.

## Sixtieth checkpoint · Keep the current review on screen

A delayed save for Atlas used to advance an open Relay review from failed r2 to passing r4 without warning. Following the active project's link from a default view could also advance the review. Both scenarios now preserve the earlier evidence and keep stale controls disabled. The save status names the project when it differs from the open review. **Review latest** still advances explicitly, as does manual **Refresh**.

Both regressions failed before the fixes and passed afterward. Formatting, Clippy, deslop-please, **just check** (64 Rust and two Node tests) and **just walkthrough-test** (20 Chromium and two recovery cases) passed. The one-hour session test began on the preceding build. Next, compare early and late readings, including state recovery on restart.

## Sixty-first checkpoint · Peak memory over an hour

Two **just soak-browser 60** runs each saved 120 changes, kept both Relay inspections open, skipped reads during simulated phone sleep and recovered state on restart. On the original build the reported Linux peak fell from 7,237,632 bytes at minute nine to 6,668,288 at minute 22. The server monitor now retains the largest resident or high-water reading in memory. A new process starts a new measurement.

The updated release finished with current RSS of 5,623,808 bytes and peak RSS of 7,200,768 bytes. Every minute the peak equaled or exceeded all prior samples. The server accumulated 0.42 CPU seconds and 4,915,200 write bytes versus 0.40 seconds and the same write count originally. The desktop made 720 reads and the phone made 120. Both retained 463 DOM nodes and 63 listeners at each minute from one to 60. Final JS heaps after forced collection were 2,076,512 and 2,079,532 bytes. This covers a single machine and simulated work. Browser process memory, provider processes and actual SSD wear remain unmeasured.

Formatting, Clippy, deslop-please, **just check** (65 Rust and two Node tests) and **just walkthrough-test** (20 Chromium and two recovery cases) passed. Next, verify the return experience after the dashboard loses its connection for an extended period while other clients make decisions.

## Sixty-second checkpoint · Reconnect without changing the review

Three consecutive background failures slow the visible tab’s automatic reads from five seconds to about 30 seconds. Manual checks, returning to a visible tab and a browser online event while disconnected can retry immediately. A successful reconnect restores normal polling and leaves earlier evidence in place until the reviewer advances. Actions remain disabled for a stale revision.

The simulated clock and HTTP failures test held Relay’s blocked result while a second client passed both checks. The first client made no reads in the next 25 seconds after the third failure, checked at 30 seconds, then reconnected manually. A second outage verified recovery on the browser online event. Five targeted repeats and the full checks passed, including formatting, Clippy, deslop-please, **just check** (65 Rust and two Node tests) and **just walkthrough-test** (21 Chromium and two recovery tests). Next, validate returning after a real server interruption in an isolated release run.

## Sixty-third checkpoint · Real server interruption

**just reconnect-browser** runs the release binary on an isolated port with disposable catch-up data. A phone-sized tab reopens Relay, then the test kills the server after commit and drops the response. The tab made four state reads over a minute of downtime, sent only one action, and kept controls disabled. The file contents and modification time remained unchanged during the outage.

A second client found r3 and selected a passing option at r4 after restart. The original tab recognized its saved r3 action, retained the r2 failure until **Review latest**, then displayed the passing checks. A second forced restart recovered r4 without a pending action. Formatting, Clippy, deslop-please, **just check** (65 Rust and two Node tests) and **just walkthrough-test** (21 Chromium and two recovery tests) passed. An extended run will check whether the behavior holds after a longer absence.

## Sixty-fourth checkpoint · Occupied ports

**just catch-up** still defaults to 4783. Run **just catch-up 0** for a free port, then pass the printed number on restart to reuse the same browser address. The saved and scratch walkthrough recipes accept the same optional port. Bind failure messages now preserve the selected mode. A different port has separate browser session storage even though the saved database is shared in the same directory.

The recovery test occupied the first port and verified all three modes’ retry commands. A second catch-up server on an available port saw the same snapshot. A separate isolated launch through the actual recipe verified a 390-pixel review, Relay correction and read position, saved Log Pose layout, Ctrl+C interruption, explicit port restart and both decisions in filtered history. Formatting, Clippy, deslop-please, **just check** (65 Rust and two Node tests) and **just walkthrough-test** (21 Chromium and three recovery tests) passed. Next, finish the extended disconnected-client run and confirm the handoff command on the final build.

## Sixty-fifth checkpoint · Testing handoff

**Start with [the two-minute catch-up](../README.md#try-a-two-minute-catch-up).** The regular recipe launched on 4783 from a disposable working directory. The phone-sized walkthrough corrected Relay, marked it read, saved Log Pose, interrupted the server with SIGINT and restarted on the same port. History showed the failed and passing choices separately. No user workspace was used for testing.

**Two-hour disconnect.** The extended **just reconnect-browser 120** run passed. The phone-sized tab made 229 state reads and one original action. The saved file stayed unchanged during downtime. The tab matched r3 after another client reached r4, preserved the earlier failure until explicit review, then showed the correction after another forced restart. This run used the release build from before the port guidance change.

**Eighty-minute idle return.** The integrated release at `08e2c91` made 960 desktop reads and zero hidden-tab reads. The server recorded zero write bytes and 24 CPU ticks at 100 ticks per second. Peak resident memory was 7,204,864 bytes and final resident memory was 6,799,360. File bytes and modification time remained unchanged. The dashboard aged the result past one hour. After the desktop corrected Relay, the returning tab retained the blocked result until explicit review. A forced restart preserved both decisions, the layout and the reading position. This was a separate local rehearsal using the release test server, Chromium and synthetic visibility changes.

**Final checks.** Formatting, Clippy, deslop-please, **just check** (65 Rust and two Node tests) and **just walkthrough-test** (21 Chromium and three recovery tests) passed. **just bench-walkthrough** measured p95 of 0.44 ms for 1,000 loopback reads. **just bench-browser** measured warm opening p95 of 24 ms at 390 pixels and 24.4 ms at 1280. Twelve idle polls transferred 3,889 response body bytes with zero measured server writes.

**Open finding.** One **just bench-history** run timed out after five seconds. Five immediate repeats, 30 diagnostic runs and another invocation through just passed. That last run measured 3.95 ms p95 for 250 mixed requests over 20,000 changes. The cause of the timeout is unknown. The five-second limit remains in place.

A seven-minute follow-up used the same five-second request timeout and disposable long history. Ten readers completed 84 batches of 250 mixed requests, 21,000 total. Median latency was 1.09 ms, p95 was 2.27 ms and the slowest request took 5.35 ms. The database contents and modification time stayed unchanged and server write bytes were zero. This did not reproduce the timeout.

**For realignment**, measure whether you can identify the stalled project and the failed requirement within two minutes. Check the handoff between the fleet, graph and earlier evidence. Hardware Android testing, live provider work, remote pairing and multi-host coordination remain outside this loopback exercise.
