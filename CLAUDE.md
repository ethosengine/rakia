# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What rakia is

Rakia is the build-manifest schema, the build-graph engine and the constellation planner for
the Elohim Protocol. It is a library workspace of two crates with no binary of its own:

- `rakia-core` — discovers every `build-manifest.json` under a root, builds the cross-manifest
  DAG (the *constellation*), and turns a list of changed paths into a topological plan.
- `rakia-brit` — gix-backed change detection between two commits and baseline refs stored at
  `refs/notes/rakia/baselines/{pipeline}`. No `git` CLI shell-outs anywhere.

The CLI that exposes this (`affected`, `plan`, `baseline`, `fingerprint`, graph commands) lives
in **brit** (`brit-cli`, under its `build` namespace; a binary named `rakia` is the deprecated
compatibility path). Brit consumes `rakia-core` / `rakia-brit` as registry crates from the
internal Nexus `elohim` registry, published by this repo's `main` CI. `rakia-executor`,
`rakia-peer`, `rakia-attest` and `rakia-cli` are commented-out workspace members: planned, not
present. `docs/composition.md` and `docs/specs/2026-04-12-rakia-design.md` hold the design.

## Commands

The Rust workspace is self-contained (deps from crates.io; the `elohim` registry in
`.cargo/config.toml` is only the publish target). Inside the elohim monorepo, native cargo is
refused by a hook unless `CARGO_TARGET_DIR` is set, so export one outside this tree first:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings   # CI's exact invocation
cargo test --workspace
cargo test -p rakia-core --test fixture_runner           # one integration test file
cargo test -p rakia-core constellation::                 # tests by name prefix
```

The schema tooling is Node and is wired through the **monorepo root** `package.json` (rakia
has none), so run these from the elohim checkout that contains this submodule:

```bash
pnpm run rakia:codegen:rs            # schemas/v1 -> rakia-core/src/generated_types.rs
pnpm run rakia:codegen:rs:verify     # drift check; pre-push and CI refuse on drift
pnpm run rakia:schema:validate       # every build-manifest.json in the monorepo worktree
node --test schemas/tests/*.test.mjs # codegen + gate-run schema unit tests (the bare directory form fails: it treats the dir as one test)
```

## Schema-as-IoC: the one rule that shapes every change

`schemas/v1/*.schema.json` are the source of truth. `rakia-core/src/generated_types.rs` is
generated from `build-manifest` and `build-plan` (the `SCHEMAS` list in
`schemas/scripts/codegen-rs.mjs`) and is never edited by hand; `manifest.rs` only re-exports
those types under engine names (`BuildStep`, `BuildGate`, …). Hand-writing a Rust type that
mirrors a schema is forbidden. A schema change is therefore: edit the schema → regenerate →
fix the engine → add a validate-script fixture if the change admits new manifest shapes.
`release-manifest.schema.json` is schema-only today (not in the codegen list).

Widening the schema is how monorepo manifests gain fields: the gate `run.cargo.env` cap and the
`attested` gate kind both landed here first, then the monorepo pin moved. A manifest field the
pinned schema does not declare fails `rakia:schema:validate` at the consumer's pre-push
(`additionalProperties: false` on most objects), so the order is schema → pin → manifest.

## How planning works (reads across three modules)

1. `discover::discover_manifests(root)` walks for `build-manifest.json`, skipping the
   directories in `SKIP_DIRS`, and parses each through the generated types.
2. `constellation::build_constellation` qualifies every step as `<pipeline>:<step>`, resolves
   `depends` across manifests by qualified name, and refuses missing targets and cycles.
3. `constellation::plan_from_changes(constellation, changed_paths)` matches paths against each
   step's `inputs.sources` / `inputs.buildProcess` globs (globset semantics, which differ from
   the monorepo's picomatch: `sophia/**` does not match the bare path `sophia`), then
   propagates to dependents and returns a `TopoPlan` grouped by parallelisable level, each step
   carrying the reasons it was marked (`changedFile` or `upstreamNode`). This is the legacy
   planner: it matches the union of both classes and keeps the first matching path, and its
   output is pinned. `plan_from_changes_classified(constellation, changed_paths, selection)`
   keeps the classes apart: each reason carries `inputClass` (`sources`, `buildProcess`,
   `upstream`), a step lists every class that matched, and `InputSelection::Sources` selects
   from a step's sources minus its own buildProcess (a pipeline file is its executor's input,
   even when a source glob covers it). `inputs::step_input_patterns` is the one rule for a
   step's inputs under a selection; brit's `build fingerprint --inputs` uses it too.
4. `build_plan::to_build_plan` converts the engine-side `TopoPlan` into the schema-defined
   `BuildPlan` wire contract. It is IO-free: content fingerprints are computed by the caller
   with a repo handle and passed in; tests pass an empty map.

`rakia-brit::changes::changed_paths_since(repo, baseline, head)` supplies step 3's input from a
gix tree diff with rename tracking on, so a rename reports both paths.

## Tests worth knowing

- `rakia-core/tests/fixtures/NN-name/` cases run against a frozen monorepo manifest set in
  `fixtures/manifests-snapshot/`; add a directory to add a case, and refresh the snapshot
  deliberately when manifest shapes change.
- `real_manifests_test.rs` and the `parse_real_manifest_*` unit tests read monorepo manifests
  by relative path and **skip** when rakia is checked out standalone (rakia's own CI), so
  passing there is not coverage of real manifests.
- `build_plan_schema_contract.rs` validates engine output against `build-plan.schema.json` with
  the `jsonschema` dev-dependency.

## Repository facts

- `elohim/brit` is a nested submodule gitlink from April 2026; `rakia-brit` depends on crates.io
  `gix 0.81`, not on it, so bumping it changes nothing in the build.
- CI (`.github/workflows/ci.yml`): fmt, clippy `-D warnings`, `cargo test --workspace` on every
  push and PR; on `main` it also runs `scripts/ci/cargo-publish-rakia.sh`, which is idempotent
  and only publishes when `[workspace.package].version` was bumped. Brit will not see a change
  until the version moves and `main` has run.
- The elohim monorepo consumes this repo as an attested submodule pin: its `build-manifest.json`
  declares `gate.projects.rakia.run.kind = "attested"` reading the `test` check on the pinned
  commit, so the monorepo never re-runs this suite locally. A pin on a branch `main` has not
  merged attests fine but never publishes crates.
