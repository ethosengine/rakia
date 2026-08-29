# Rakia — Distributed Build Substrate Roadmap

**Rakia** (רָקִיעַ, "firmament") is a Rust-native distributed build substrate for the Elohim Protocol. Peers describe what to build via manifests (the constellations). Diverse peers construct the artifacts. The elohim orchestrate across them. Rakia is the expanse that holds it all.

## Where we're coming from

Many systems inspired rakia — Jenkins (operational familiarity), Nix/Guix (content-addressed derivations), Bazel/Buck2 (hermetic DAG execution), in-toto (supply chain attestation), Radicle CI broker (P2P build attestation). Jenkins ran the monorepo for over a year and surfaced the pain that made the need for something different undeniable. But rakia starts from the protocol's own physics, not from any predecessor's architecture.

The monorepo currently has:
- 8 `build-manifest.json` files (declarative build descriptions)
- A Groovy/JS DAG walker running in shadow mode alongside Jenkins
- Pipeline baselines stored as Jenkins artifacts (fragile)
- A pre-push hook with independent change detection

This works. But the build system is a script on one machine, not protocol infrastructure. It can't express its own inputs. It can't produce attested artifacts. It can't dispatch work to peers. Rakia changes that.

## Three Stages

Each stage unlocks a protocol capability. Full details in dedicated documents.

### Stage 1: Root (current target)

The build system becomes protocol-legible. Schema-driven development: the protocol defines what building means before any execution logic is written. Manifests are schema-validated ContentNode types. Baselines live in git. One builder, but it's an executor reading manifests — not a policy engine.

**Capability unlocked:** Build legibility. Any protocol participant can see what was built, from what, and why.

**6 sprints, decomposed by protocol capability (not by crate):**

| # | Sprint | Capability |
|---|--------|-----------|
| **1** | The Protocol Defines What Building Means | Schema-first: BuildManifest, BuildAttestation, BuildSchema meta-schema defined as protocol law. Rust types generated from schema. Existing manifests validate. |
| **2** | The Firmament's Physics | DAG construction + change propagation. Schema-validated manifests parsed into dependency graph. Ordered build plan from changed paths. |
| **3** | The Firmament Sees the Repository | brit/gix change detection. Baseline refs in git (`refs/notes/rakia/baselines`). Migration from Jenkins `pipeline-baselines.json`. |
| **4** | The Firmament Speaks | CLI: `rakia ci`, `rakia affected`, `rakia plan`, `rakia baseline`. Three consumers (Jenkins, pre-push, steward) ask the same oracle. |
| **5** | The Firmament Builds | Local subprocess execution. Content-hashed outputs (artifact CIDs). Jenkins becomes `sh 'rakia build'`. |
| **6** | The Firmament Attests | Build outputs become `BuildAttestationContentNode`. Same attestation surface as brit code review. Reach annotation on attestation. |

Each sprint gets its own plan file in `stage-1-root/`.

### Stage 2: Canopy (future)

Multiple peers build. Threshold attestation. Jenkins is one builder among many. Builder reputation follows stewardship affinity.

**Capability unlocked:** Build diversity. No single builder is trusted.

See [stage-2-canopy.md](stage-2-canopy.md) for details — including the **compute envelope** that every claim/dispatch/result must carry once a build runs on a peer's machine (monorepo backlog `epr:compute-envelope-virtual-peer-contract`, born from the 2026-08-29 workspace OOM).

### Stage 3: Forest (aspirational)

Self-building. The orchestrator is a coordinator function. Governance-aware scheduling. The build graph is navigable content. Elohim agents audit reproducibility. Jenkins is gone.

**Capability unlocked:** The application tends its own infrastructure.

See [stage-3-forest.md](stage-3-forest.md) for details.

## Design Principles

1. **Schema-driven development.** The protocol schema defines what building means. Rust types are generated from or validated against the schema. Rakia never invents a type the schema doesn't own.

2. **Manifests are data, not code.** `build-manifest.json` is a declarative description of inputs, outputs, and dependencies. The "how to build" lives in executor plugins, not in the manifest.

3. **One graph, three consumers.** The same manifest-driven DAG serves Jenkins CI, the pre-push hook, and future steward builds.

4. **Content-addressed everything.** Input hashes determine cache validity. Output CIDs identify artifacts. Baseline refs are content-addressed. Every link is verifiable.

5. **Attestation = governance.** A build attestation is structurally identical to a code review attestation. Same ContentNode. Same accumulation toward reach thresholds.

6. **Additive migration.** Each sprint produces working software. Jenkins doesn't break. No flag day.

## Composition

Rakia is composed from four sources. See [composition.md](../composition.md) for the full model.

```
Protocol Schemas  ->  Brit (covenant on git)  ->  Rakia (firmament)
                                                      ^
                                    Storage / Steward peer infrastructure
```

## Relationship to Other Components

| Component | Relationship |
|-----------|-------------|
| **brit** | Rakia uses brit/gix for all git operations. Brit reserves `BuildManifestContentNode` and `BuildAttestationContentNode` in its schema. Rakia implements them. brit is a submodule of rakia. |
| **protocol schemas** | Source of truth for all rakia types. Vendored in `schemas/elohim-protocol/`; authoritative copy in `elohim/sdk/schemas/v1/`. |
| **elohim-storage / steward** | P2P infrastructure (swarm, discovery, protocols) for Stage 2+ peer dispatch. Build attestations are DHT-notarized ContentNodes (source of truth: DHT, projected to storage). Artifacts are content-addressed — CID is identity. |
| **build-manifest.json** | 8 existing manifests are the Stage 0 foundation. Evolve to schema-validated `BuildManifestContentNode`. |
| **Jenkins** | Becomes a thin shell calling `rakia build` after Sprint 5. Superseded entirely in Stage 3. |
| **Pre-push hook** | Calls `rakia affected` after Sprint 4. |
| **doorway** | Deployment promotion (reach elevation) flows through doorway's existing machinery. |

## How to Read the Plans

Sprint plans in `stage-1-root/` follow the [superpowers writing-plans skill](https://github.com/obra/superpowers) format: bite-sized tasks, TDD-first, implementation-ready.

Stage 2 and 3 summaries are in `stage-2-canopy.md` and `stage-3-forest.md`. They'll be decomposed into sprint plans when the prior stage nears completion.

Full design spec: [`docs/specs/2026-04-12-rakia-design.md`](../specs/2026-04-12-rakia-design.md).
