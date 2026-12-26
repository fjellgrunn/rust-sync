# Using fjell-sync 0.2.0 with an agent

A disconnected client edits what it saw. The authority must decide whether a grant and a base revision are still current.

For authorized owner snapshots, use the [read-1 playbook](docs/read-1.md).
Check Linux r3 withdraws the previous identity while Mac 2 stays supported.
The synthetic replay uses no customer records.

**Read first.** Open [FJELL_AGENT.json](FJELL_AGENT.json) beside this file. Check `distribution` against the application before selecting `start`, `checkout`, `edit`, `reconcile`. Use a checked source revision and its lockfile. A version label alone does not establish registry availability.

Use the updated authority returned by reconciliation. Test a valid replay, reused ID with changed intent and an unauthorized attempt. Keep persistence outside the deterministic state transition.

**Skip it when appropriate.** An always-online form with an atomic conditional write and no offline queue can use the store's native revision check.

**First test.** Revoke the grant before delivery or advance the authoritative revision. A stale or disallowed change must not overwrite the newer value.

Choose the [API references](agent/api.md), [integration guide](agent/use.md), [verification steps](agent/verify.md) or [task instructions](agent/SKILL.md). Use the source instructions only in a matching checkout. This guidance grants no access or permission to change a service.

---

## Working in the source repository

The following project notes apply to the source checkout. Some commands and links refer to tests or tools omitted from installed packages. Check the cited revision before comparing results.

# Working on rust-sync

Reconcile disconnected edits with authoritative revisions and explicit conflicts. This is a source release. Read the [README](README.md) and
[playbook](docs/playbooks.md). Use only local synthetic data for checks.
A projection is insufficient for a replacement. Preserve typed IDs, including
zero, immediate-parent-first containment and independent references. Never
silently fill in missing fields or treat an unsupported guarantee as available.

## Before opening a change

1. Add a failing example and describe the expected observable behavior.
2. For wire changes, update the [specification](https://github.com/fjellgrunn/specification)
   and the [shared conformance suite](https://github.com/fjellgrunn/conformance).
   Apply equivalent tests to each implementation. Keep prior fixtures versioned.
3. Run the commands below from a clean checkout. Record failures, skips and
   environment differences. Never publish as a side effect of testing.

```sh
cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings
cargo test --locked && cargo run --locked --example demo
```
