# Verify fjell-sync 0.1.0

## Reproduce from source

[Baseline 0.1.0 at f2b2792c1548](https://github.com/fjellgrunn/rust-sync/tree/f2b2792c1548837ab48ec5243e14771f301ca9f8) · [Evidence file](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/tests/offline.rs)

Run source checks only from a clean, trusted checkout. An installed package may omit the test suite. Read the test file, fixtures, hooks and service requirements before running any commands. Installation may download dependencies and execute project build steps.

Use Rust 1.89+ and the checked lockfile. Inspect feature flags and ignored cases. Test optional drivers independently.

```sh
cargo test --locked --test offline
```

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
