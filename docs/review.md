# Design review · candidate 1

We asked Astra 6.3 high, Opus 5.5 high and Carbon to independently review each of seven dimensions. Each received the same [design](design.md) and one dimension. These are proposed release conditions. A test below describes what to prove, and does not imply implementation.

| Dimension | Astra | Opus | Carbon |
| --- | --- | --- | --- |
| Architecture | Fence effects and bind evidence | One journal, one authority initially | Prefer static owner, bound CLI lifetimes |
| Recovery | Committed claims survive elections | Record intent before effects | Contain orphan processes and plan for owner loss |
| Isolation | Restrict mounts, network and credentials | Human controls require distinct permissions | Scope broadcasts and isolate shared Git state |
| Autonomy | Revoke offline authority, invalidate stale evidence | Limit expansion, independent reviewers | Pin tests and block weaker fallback approvals |
| Attention | Rank changes, expose unconfirmed stops | Limit backlog noise, count accepted progress | Show goal drift and accumulated debt |
| Resources | Reserve host headroom and bound retention | Batch durable delivery and limit worktrees | Limit broadcast wakes and repeated gates |
| Scope | One verified unattended journey | Define evidence and a first release | Phase live tests and allow local delivery |

## Decisions for the next revision

1. Prove one owner, one installed harness and one browser first. Complete an approved task through restart, a human decision, fresh verification and a recorded local result. A terminal state alone cannot establish success. Retain the larger fleet design as a separate milestone.
2. Journal intent before any effect. Record operation ID, attempt, authority generation, expected state and outcome. Kill the process between every pair of transitions. An unknown outcome requires reconciliation, never an automatic retry against a non-idempotent destination.
3. One writer in the spike. Manual takeover requires proof the previous writer has lost authority. Multi-voter deployment must prove durable majority commits, fresh elections and stale generation rejection across partition and suspend. Only isolated computation can continue offline. Publishing requires current online authorization. Surface unreachable workers as unconfirmed after stop.
4. Give each attempt a scoped identity. Human-only commands require the paired owner. Keep executable hooks, shared Git metadata, other projects and unrelated credentials outside the worker sandbox. Test descendants, network policy and cross-project messages. Do not present a worktree as a sandbox.
5. Bind acceptance to contract revision, integrated commit, gate definitions and dependency evidence. Changing any input invalidates dependent approvals. Gate changes need independent approval. Bound continuation in units and time. Autonomous expansion requires preauthorization. Referees cannot waive hard gates. Protect review independence when switching providers.
6. Show the top three blockers with the total queue visible. Preserve stale drafts for reconfirmation. Never auto-approve an expired decision. On mobile, identify a misleading live heartbeat, a non-goal violation and an urgent blocker within 120 seconds. Show primary evidence and dissent alongside summaries.
7. Reserve memory, disk and CPU before attempting work. Account for descendants and build artifacts separately. Stop accepting new work before storage exhaustion. Compact pinned sessions without erasing required evidence. Measure ten sessions with 200 messages per second, latency, writes and crash recovery before tuning group commit. Wake only after commit.
8. Limit broadcast wakeups to eligible recipients. Retry failed axes selectively when the evidence is unchanged. When quota is unknown, cap concurrency and stop on throttling. Use clean builds for acceptance where cache integrity is uncertain.
9. On permanent owner loss, surface blocked work and offer recovery from an explicitly provisioned mirror. An unavailable dirty checkout cannot be reconstructed from the journal. Test local delivery without hosted CI, conflict takeover and child process termination before adding failover.
