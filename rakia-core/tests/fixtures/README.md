# Rakia Fixtures

Each subdirectory `NN-name/` is a fixture case. The runner asserts that
`plan_from_changes(constellation, changed-paths)` produces the expected plan.

## Fixture format

```
NN-name/
├── changed-paths.json     # { "paths": ["src/foo.ts", ...] }
└── expected-plan.json     # { "expectedSteps": ["pipeline:step", ...] }
```

The runner constructs a constellation from `manifests-snapshot/` (NOT live manifests),
runs `plan_from_changes`, flattens levels into a sorted set of qualified names,
and compares against `expectedSteps` (also sorted). Order within levels doesn't
matter — only set membership.

## Updating the manifests snapshot

The snapshot is intentionally frozen. To update (e.g., a real manifest changes
in a way that should affect fixture expectations):

1. Update `manifests-snapshot/` with the new manifest content.
2. Update each affected fixture's `expected-plan.json`.
3. Commit both together — the diff is the audit trail.

## Why a sophia stub manifest exists

`sophia-stub-build-manifest.json` is a TEST FIXTURE only. The real elohim
repo has a cross-pipeline dep `elohim:build-angular -> elohim-sophia:build-sophia-umd`
but the sophia git submodule has no `build-manifest.json` of its own. The stub
satisfies the dependency so the constellation builds in tests. Replace when
sophia ships a real manifest.

## Adding a fixture

1. Pick a real change scenario (ideally one that previously caused a CI bug).
2. Create `NN-description/` with `changed-paths.json` and `expected-plan.json`.
3. Run `cargo test -p rakia-core --test fixture_runner` to verify it passes.
