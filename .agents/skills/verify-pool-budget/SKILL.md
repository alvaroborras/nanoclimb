---
name: verify-pool-budget
description: Check greedy swarm budget stops with Loom when changing LivePoolBudget, worker spend reporting, leg completion, or the cap refresh path.
---

# Verify greedy pool budget stops

Moving an already reported leg cost into committed spend must leave the stop decision unchanged at a fixed cap. A missed stop can allow extra paid work, and a false stop can end a worker early.

From the repository root with Rust and Cargo (checked with 1.98.0), leave LOOM_* overrides unset and run

```sh
cargo run --locked --manifest-path .agents/skills/verify-pool-budget/check/Cargo.toml --target-dir target/verify-pool-budget
```

Cargo installs Loom 0.7.2 through the nested lockfile. Expect six lines. Any FAIL exits 1. Compilation errors, a Loom panic or incomplete exploration are inconclusive.

## Regression

Expect all six cases to pass with the mutex fix. Before the fix only the concurrent cap 6 case failed. All amounts are nano-USD.

1. With 3 committed, slot 0 reports 2 and slot 1 reports 1. The cap is 6.
2. Slot 0 finishes. commit_slot clears its 2 and pauses before storing 5 committed.
3. Slot 1 reads 0 and 1, then 3 committed. refresh_and_exceeded sees 4 and returns false without rereading the plan.
4. Slot 0 stores 5. The next quiet read sees 6 again.

Now total_live_nano holds the committed spend mutex throughout the slot scan. commit_slot holds the same mutex from before clearing the slot until the new total is stored. The plan refresh runs outside the lock. The cap 7 case guards against a false stop from double counting.

## Coverage and maintenance

Last confirmed at 77a75b28855814e7ef253cc86fa25e34a68a62c0. Review drift including local edits with

```sh
git diff 77a75b28855814e7ef253cc86fa25e34a68a62c0 -- src/agent.rs src/runner.rs src/cost.rs
```

- check/build.rs includes the working tree's LivePoolBudget struct and impl from src/agent.rs. Check extraction boundaries and that all shared operations still use Loom types. The harness uses new, set_slot_inflight, commit_slot, total_live_nano and refresh_and_exceeded with a Loom mutex for committed spend and Loom atomics for slots and cap using the original orderings. NanoUsd comes from src/cost.rs.
- Review callers manually. In src/runner.rs execute_single_leg_turn reports spend, execute_assigned_leg computes the final cost and complete_assigned_leg serializes successful commits under the pool mutex. In src/agent.rs exceeded_cost_cap can check without that mutex after reporting its own cost. Assume the local cap permits continuing.
- check/src/main.rs explores two slots, one successful transfer, and one competing check plus quiet checks before spawn and after join. Spend stays 6, so cap 6 must stop and cap 7 must continue. The path encodes a fixed successful load_plan result. No changing caps, further telemetry, failed legs, slot reuse, worker scheduling outside these calls, or proof of actual billing limits. Loom covers its modeled memory behaviors.

For a failure, reconstruct the loads and stores for that phase and check whether the callers still permit that order. If a new lock excludes it, model the lock and both callers. If the order remains possible, report the sequence and harm. Keep the failing check. For intended changes update the harness and assumptions to match the reviewed contract, then rerun. In a disposable checkout change the first >= pool_cap in refresh_and_exceeded to > pool_cap. Both quiet cap 6 checks must fail. Restore the source and rerun. Only advance both commit references after confirming the model matches the new committed code and recording the new results.
