# Rakia Design Specification

**Date:** 2026-04-12
**Status:** Approved
**Author:** Matthew Dowell + Claude Opus 4.6

## TL;DR

Rakia is a native Rust distributed build substrate for the Elohim Protocol. It reads declarative, schema-validated build manifests, walks the dependency graph, dispatches work to diverse peers, and produces content-addressed, attested artifacts. It is not a fork of any existing build system — it is composed from protocol materials (petgraph, brit/gix, libp2p, EPR content addressing). Schema-driven development: the protocol schema defines what building means before any Rust is written.

## 1. Problem

53 of the last 96 fix commits in the Elohim monorepo were build/CI/environment sync failures. Root cause: the build system cannot express its own inputs. Jenkins pipelines are imperative scripts that discover dependencies at runtime. The gap between developer machines and build environments is bridged by trial and error.

Deeper: when only one person can build the thing, power concentrates through technical obscurity. The build system must be legible to every protocol participant.

## 2. Vision

Artifacts are ContentNodes. A build manifest is a ContentNode — addressed by CID, carrying three-pillar metadata (lamad: what it does, shefa: who contributed, qahal: who governs). The build system is protocol infrastructure, not a script on one machine.

The firmament (rakia) is the expanse across which the hosts construct together. Peers are stars. The build graph — the manifests and their dependencies — is the constellation. Rakia holds them in their places and courses.

## 3. Composition Model

### 3.1 Four dependency sources

```
Protocol Schemas (elohim/sdk/schemas/v1/)
    | defines ContentNode types, reach enum, attestation format, build schema meta-schema
    v
Brit (covenant on git)
    | provides git primitives, change detection, attestation surface, reach-per-ref
    v
Rakia (firmament for builds)
    ^
    | swarm, discovery, peer tracking, request-response codec, ContentNode storage
elohim-storage / steward peer infrastructure
```

Rakia doesn't talk to git directly — it talks to brit. Rakia doesn't invent its own attestation format — it uses brit's. Rakia doesn't define reach levels — it reads them from the protocol schema. Rakia doesn't build its own P2P layer — it uses the same libp2p infrastructure as elohim-storage and steward.

### 3.2 Submodule topology

```
rakia/
  elohim/brit/          # submodule -> ethosengine/brit (git covenant layer)
  schemas/
    elohim-protocol/    # vendored from elohim/sdk/schemas/v1/ (protocol law)
```

### 3.3 Integration points (parallel tracks)

Rakia and brit evolve on parallel tracks. When a brit phase completes, rakia gains capability. But rakia never blocks on brit — each sprint declares what it can do with brit's current state and what unlocks when the next brit phase lands.

| Rakia capability | Requires from brit | Requires from protocol | Requires from storage/steward |
|---|---|---|---|
| Schema-validated manifests | — | `BuildManifestContentNode` schema | — |
| Change detection | brit/gix diff against baseline ref | — | — |
| Baseline refs | brit notes-ref API (`refs/notes/rakia/baselines`) | — | — |
| Manifest as ContentNode | ContentNode adapter (brit Phase 2) | `BuildManifestContentNode` schema | ContentNode storage API |
| Build attestation | attest surface (brit Phase 1 trailers) | `BuildAttestationContentNode` schema | attestation storage |
| Reach-aware promotion | reach-per-ref model | reach enum | — |
| Peer dispatch | — | libp2p protocols | swarm, discovery, peer tracking, request-response codec |

## 4. Design Principles

### 4.1 Schema-driven development

The protocol schema defines what building means. Rust types are generated from or validated against the schema. Rakia never invents a type the schema doesn't own. This is the same IoC pattern as: protocol schema -> DNA constants, protocol schema -> TypeScript types, view schema -> Rust structs -> TS codegen.

Three schemas govern rakia:

| Schema | Defines | Lives in |
|---|---|---|
| `BuildManifestContentNode` | What a build manifest IS — inputs, outputs, dependencies, pillar coupling | `schemas/elohim-protocol/v1/build-manifest.schema.json` |
| `BuildAttestationContentNode` | What a build attestation IS — agent, hardware, input hash, output CID, reach | `schemas/elohim-protocol/v1/build-attestation.schema.json` |
| BuildSchema meta-schema | What a pluggable build schema IS — the shape of the trait, vocabulary declaration | `schemas/elohim-protocol/v1/build-schema.schema.json` |

The `ElohimBuildSchema` is the first instance of the meta-schema. Its vocabulary — Angular build, Rust compile, WASM compilation, Docker image, seed data transform — is declared in a schema, not hardcoded in Rust match arms.

### 4.2 Manifests are data, not code

`build-manifest.json` is a declarative description of inputs, outputs, and dependencies. Rakia reads it; it doesn't execute arbitrary scripts. The "how to build" lives in executor plugins, not in the manifest.

### 4.3 One graph, three consumers

The same manifest-driven DAG serves Jenkins CI, the pre-push hook, and future steward builds. No more three systems independently guessing "what changed."

### 4.4 Content-addressed everything

Input hashes determine cache validity. Output CIDs identify artifacts. Baseline refs are content-addressed. Attestations reference CIDs. Every link is verifiable.

### 4.5 Attestation = governance

A build attestation is structurally identical to a code review attestation. Both are ContentNodes with agent capability claims. Both accumulate toward reach-elevation thresholds. The build system doesn't invent its own trust model — it uses the protocol's.

### 4.6 Additive migration

Each sprint produces working software. Jenkins doesn't break. The pre-push hook doesn't break. Shadow mode validates before authority transfers. No flag day.

## 5. Six Design Discoveries from Brit

These principles, surfaced during the brit (EPR-applied git) schema session, govern rakia's architecture:

1. **Reach IS deployment promotion.** The protocol's 8-level reach enum maps to build artifact lifecycle: `self` (local build) -> `trusted` (CI passed) -> `community` (staging verified) -> `public` (production deployed). Promoting a build is a reach-elevation proposal with the same governance surface as a merge.

2. **CI doesn't own governance.** Rakia reads deployment-promotion requirements from the parent EPR. The build system is an executor, not a policy engine.

3. **Baselines belong in git, not CI artifacts.** Pipeline baselines are git refs or notes-refs: durable, content-addressed, visible to every tool that reads the repo.

4. **AppSchema trait pattern.** Generic engine + pluggable schema. The engine knows how to walk a DAG and dispatch tasks. The schema knows what the tasks mean.

5. **Build attestation = commit attestation.** Same attestation surface, same ContentNode, same agent capability claims, same accumulation toward governance thresholds.

6. **Seven-verb pipeline maps to build lifecycle.** CLAIM (manifest declares outputs) -> ENCOUNTER (source changes trigger) -> DEMONSTRATE (CI runs build+tests) -> WITNESS (peers attest output) -> BECOME (artifact promoted to higher reach) -> SETTLE (economic credit) -> RENEW (next change cycle).

## 6. Crate Structure

```
rakia/
  rakia-core/          # DAG builder, content hasher, manifest types (schema-generated),
                       # BuildSchema trait (schema-derived)
  rakia-executor/      # Local subprocess executor (Stage 1)
  rakia-peer/          # P2P task dispatch via libp2p (Stage 2+)
                       # Uses elohim-storage/steward peer infrastructure
  rakia-attest/        # Build attestation ContentNode production
                       # Same attestation surface as brit
  rakia-cli/           # CLI binary: rakia ci, rakia affected, rakia plan, rakia build, rakia attest
  rakia-brit/          # brit/gix integration: change detection, baseline refs
```

## 7. Four-Stage Arc

### Stage 1: Root (current target — 6 sprints)

The build system becomes protocol-legible. Manifests are schema-validated ContentNode types. Baselines live in git. One builder (Jenkins or steward), but the builder is an executor reading manifests — not a policy engine. Anyone can read the build graph and trace an artifact to its recipe.

**Capability unlocked:** Build legibility. Any protocol participant can see what was built, from what, and why.

See Section 8 for sprint decomposition.

### Stage 2: Canopy (summary)

Multiple peers build. A manifest arrives at a peer with matching hardware and toolchain; that peer builds, attests, and publishes. Threshold attestation — N of M diverse peers agree before an artifact reaches `reach=public`. Jenkins is one builder among many. Builder reputation follows the stewardship affinity model — mastery gate, not token incentive.

**Capability unlocked:** Build diversity. No single builder is trusted. Artifacts are network-verified.

**Depends on:** Steward network operational, reproducible builds for Rust/WASM, rakia-peer using storage/steward P2P infrastructure, brit Phase 2+ (ContentNode adapter).

See `docs/plans/stage-2-canopy.md` for details.

### Stage 3: Forest (summary)

Self-building. Rakia itself is built by the network it implements. The orchestrator is a coordinator function, not a Jenkinsfile. Build scheduling is governance-aware (qahal). Resource allocation follows stewardship economics (shefa). The build graph is navigable content in the app (lamad). Elohim agents audit reproducibility and narrate build health.

**Capability unlocked:** The application tends its own infrastructure. The build system is legible, diverse, and self-governing.

**Depends on:** Stage 2 operational, elohim agent layer, governance gateway integrated with reach-elevation proposals.

See `docs/plans/stage-3-forest.md` for details.

## 8. Stage 1 (Root) Sprint Decomposition

Each sprint unlocks a protocol capability. Schema-driven development: the protocol defines what building means before any execution logic is written.

### Sprint 1: The Protocol Defines What Building Means

The protocol schema defines BuildManifestContentNode, BuildAttestationContentNode, and the BuildSchema meta-schema. Rust types are generated from or validated against the schema. The existing 8 manifests validate. ElohimBuildSchema declares its vocabulary as schema, not Rust enums.

**Delivers:**
- `BuildManifestContentNode` JSON Schema in `schemas/elohim-protocol/v1/`
- `BuildAttestationContentNode` JSON Schema
- BuildSchema meta-schema (defines what a pluggable build schema is)
- `ElohimBuildSchema` instance schema (declares Angular, Rust, WASM, Docker, seed vocabulary)
- Codegen pipeline: schema -> Rust types (same pattern as `schema:codegen:rs`)
- Validation: all 8 existing `build-manifest.json` files pass schema validation
- Migration path: existing manifest format -> schema-validated format (additive fields, backward compatible)

**Acceptance criteria:**
- `pnpm run schema:validate` passes for all 8 manifests
- Rust types in rakia-core are generated from or constrained by schemas
- Changing a schema field and running codegen updates the Rust type
- ElohimBuildSchema vocabulary is entirely declared in schema, zero hardcoded match arms

### Sprint 2: The Firmament's Physics

Parse schema-validated manifests into the dependency graph. Walk the DAG to produce an ordered build plan given a set of changed file paths. The BuildSchema trait (schema-derived) provides the extension point.

**Delivers:**
- `rakia-core` manifest parser reading schema-validated `build-manifest.json`
- petgraph DAG construction from inter-step and inter-manifest dependencies
- Given a set of changed paths, walk DAG and produce ordered build plan
- BuildSchema trait implemented by ElohimBuildSchema
- All 8 existing manifests parse and produce a valid DAG
- Cross-manifest dependency resolution (e.g., elohim-app depends on sophia UMD)

**Acceptance criteria:**
- All 8 manifests parse into typed structs
- DAG has no cycles (validated)
- `plan_from_changes(changed_paths) -> Vec<BuildStep>` returns correct topological order
- Changing a source file in sophia triggers sophia build + elohim-app build (transitive dependency)

### Sprint 3: The Firmament Sees the Repository

Change detection via brit/gix object store. Baseline management as git refs. Migration bridge from Jenkins `pipeline-baselines.json`. Changed paths feed into Sprint 2's DAG walker.

**Delivers:**
- `rakia-brit` crate linking against brit/gix
- Change detection: given baseline ref and HEAD, produce changed paths via gix object store (no shell-out)
- Baseline read/write: `refs/notes/rakia/baselines/{pipeline}` — content-addressed, durable
- Migration: read existing `pipeline-baselines.json`, write as baseline refs (one-way)
- Integration: changed paths from brit -> DAG walker from Sprint 2 -> build plan

**Acceptance criteria:**
- Change detection produces same results as `git diff --name-only <baseline> HEAD`
- Baselines survive Jenkins post-block failures (they're in git, not artifacts)
- Migration from `pipeline-baselines.json` produces equivalent baseline refs
- End-to-end: from repo state to build plan without shelling out to git

### Sprint 4: The Firmament Speaks

CLI that any consumer can call. Jenkins, pre-push hook, and future steward invoke the same binary with the same algorithm. Structured JSON output.

**Delivers:**
- `rakia-cli` binary
- `rakia ci --repo=. --baseline=auto` — detect changes, walk DAG, output build plan as JSON
- `rakia affected --repo=. --since=<ref>` — list affected manifests/steps (for pre-push hook)
- `rakia plan --repo=. --manifest=<path>` — show build plan for single manifest
- `rakia baseline read|write|migrate` — manage baseline refs
- Output is structured JSON — callers parse it, rakia doesn't execute

**Acceptance criteria:**
- `rakia ci` output matches what the Groovy build-graph walker produces (shadow-mode parity)
- `rakia affected` can replace the pre-push hook's change detection
- Jenkins can call `rakia ci` and parse the JSON output
- Zero git CLI shell-outs in the entire pipeline

### Sprint 5: The Firmament Builds

Local subprocess execution with concurrency control. Content hashing of outputs. Jenkins becomes a thin shell calling `rakia build`.

**Delivers:**
- `rakia-executor` crate: tokio tasks, concurrency semaphore, subprocess dispatch
- `rakia build --repo=. --baseline=auto` — detect, plan, execute, update baseline
- Content hashing of outputs — artifact gets a CID on production
- Structured build log: each step produces result record (pass/fail, duration, output CID, stderr digest)
- Jenkins integration: `sh 'rakia build --output=json > build-result.json'`

**Acceptance criteria:**
- `rakia build` produces the same artifacts as the current Jenkins pipeline
- Build steps run in correct topological order with parallelism where the DAG allows
- Each artifact has a deterministic CID
- Baseline refs updated on successful build
- A failing step halts dependent steps but not independent ones

### Sprint 6: The Firmament Attests

Build outputs become attested ContentNodes. Same attestation surface as brit code review. Foundation for Stage 2 diverse attestation.

**Delivers:**
- `rakia-attest` crate producing `BuildAttestationContentNode`
- Attestation carries: builder agent ID, hardware profile, input content hash, output CID, test results hash, timestamp, reach level
- `rakia build --attest` — build and produce attestation alongside artifact
- Attestation format compatible with brit's attestation trailers/ContentNodes
- Reach annotation: local build = `self`, CI build = `trusted`

**Acceptance criteria:**
- Attestation validates against `BuildAttestationContentNode` schema
- Attestation links to manifest CID and artifact CID
- Same attestation format works for build attestation and code review attestation (structural unification)
- Reach level on attestation matches the deployment context

## 9. Existing Foundation

Rakia doesn't start from zero. The monorepo already has:

- **8 `build-manifest.json` files** — these become test fixtures and migration targets for Sprint 1
- **A Groovy DAG walker** (`genesis/orchestrator/build-graph.groovy`) — Sprint 4 validates parity against this
- **A working Jenkins orchestrator** (`genesis/orchestrator/Jenkinsfile`) — becomes a thin shell calling `rakia build` after Sprint 5
- **A pre-push hook** (`.husky/pre-push`) — calls `rakia affected` after Sprint 4
- **Pipeline baselines** (`pipeline-baselines.json` Jenkins artifact) — migrated to git refs in Sprint 3

## 10. What's Deferred

| Item | Deferred to | Why |
|---|---|---|
| P2P build dispatch | Stage 2 (Canopy) | Requires steward network and reproducible builds |
| Threshold attestation (N of M) | Stage 2 | Requires multiple builders |
| Builder reputation / affinity | Stage 2 | Requires stewardship economics |
| Governance-aware scheduling | Stage 3 (Forest) | Requires governance gateway |
| Self-building | Stage 3 | Requires Stage 2 operational |
| Elohim agent auditing | Stage 3 | Requires agent layer |
| Build graph in the app UI | Stage 2-3 | Nice to have, not blocking |
| Manifest publication to DHT | Stage 2 | Filesystem remains source of truth in Stage 1 |

## 11. Open Questions for Human Judgment

1. **Schema codegen tooling.** The protocol already has `schema:codegen:ts` and `schema:codegen:rs`. Should rakia's Rust types use the same codegen pipeline, or does rakia need its own (since it's a separate repo with vendored schemas)?

2. **ElohimBuildSchema vocabulary scope.** The current monorepo builds Angular, Rust (native + WASM), Docker images, pnpm packages, and seed data. Should the schema enumerate all of these from Sprint 1, or start with 2-3 (e.g., Rust + Angular) and grow?

3. **When does Jenkins stop being the executor?** Sprint 5 makes `rakia build` capable of local execution. But Jenkins still provides the container environment, secrets, artifact publishing, and deployment. The cutover from "Jenkins calls rakia" to "rakia replaces Jenkins" is a separate decision with infrastructure implications.

4. **Pre-push hook migration timing.** Sprint 4 makes `rakia affected` available. Should the pre-push hook switch immediately, or run both (current grep detection + rakia) in shadow mode first?
