# Verify fjell-sync 0.2.0

## Reproduce from source

[Baseline 0.2.0 at 40e8681232ee](https://github.com/fjellgrunn/rust-sync/tree/40e8681232eec981a995e7545474afbd57188a64) · [Evidence file](https://github.com/fjellgrunn/rust-sync/blob/40e8681232eec981a995e7545474afbd57188a64/tests/offline.rs)

Run source checks only from a clean, trusted checkout. An installed package may omit the test suite. Read the test file, fixtures, hooks and service requirements before running any commands. Installation may download dependencies and execute project build steps.

Use Rust 1.89+ and the checked lockfile. Inspect feature flags and ignored cases. Test optional drivers independently.

```sh
cargo test --locked --all-targets
cargo run --locked --example read1 < fixtures/build-84.json
```

For read-1, compare all seven steps to [the fixture](../fixtures/build-84.json).
Confirm 2 of 9 before all IDs are available. Invalidate Linux 1 at r3,
retain Mac 2 and reject a continuation after a grant changes.

## Test the consumer separately

The following is a proposed application exercise. The linked source check covers one part of the problem. It cannot certify the consuming application.

1. Check out a permitted view. Queue one identified edit. Deliver it twice to the authority, then replay a different edit from the original base.
2. **Observe success.** The repeated operation preserves the first accepted result without applying a second mutation. The authority chooses the revision.
3. **Break one assumption.** Revoke the grant before delivery or advance the authoritative revision. A stale or disallowed change must not overwrite the newer value.
4. **Check the boundary.** Persist the outcome and record consistently in the host. An in-memory replay test cannot establish crash recovery across process restarts.

Start with an assertion that fails for the intended reason. A missing tool, permission failure or skipped case cannot serve as that failure. Restore the correct implementation, repeat both checks and keep the failing fixture in the suite.

## Handoff

Show operation IDs, base and result revisions, and the number of committed effects. Keep actual user payloads out of the report.

Record the revision, runtime, command, exit status and skipped services. Separate the observed baseline, the observed application result and what remains unverified. Stop when the version or surface differs from the one reviewed. Request an updated source reference before proceeding.

[Integration](use.md) · [Machine contract](../FJELL_AGENT.json)
