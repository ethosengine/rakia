# Rakia — Distributed Build Substrate Roadmap

**Rakia** (רָקִיעַ, "firmament") is a Rust-native distributed build substrate for the Elohim Protocol. Peers describe what to build via manifests (the constellations). Diverse peers construct the artifacts. The elohim orchestrate across them. Rakia is the expanse that holds it all.

## Where we're coming from

The monorepo currently has:
- 8 `build-manifest.json` files (declarative build descriptions)
- A Groovy/JS DAG walker (`build-graph.groovy`) running in shadow mode alongside the legacy `PIPELINES` map
- Jenkins as the sole executor
- Pipeline baselines stored as Jenkins artifacts (fragile — lost if post-block fails)
- A pre-push hook with independent change detection (doesn't share the graph walker)

This works. But the build system is a Jenkins script, not protocol infrastructure. It can't express its own inputs. It can't produce attested artifacts. It can't dispatch work to peers. And it concentrates the "who can build" question into whoever has Jenkins access.

## Where we're going

The [P2P-native build system roadmap](https://github.com/ethosengine/elohim/blob/dev/genesis/plans/2026-03-20-p2p-native-build-system-roadmap.md) defines four stages. Rakia implements them:

### Stage 0 — Seed (current)

Jenkins orchestrator reads manifests. Shadow-mode graph walker validates against legacy algorithm. Single trusted builder. Baselines in Jenkins artifacts.

**What exists:**
- `genesis/orchestrator/Jenkinsfile` (~1325 lines)
- `genesis/orchestrator/build-graph.groovy` (shadow-mode DAG walker)
- 8 `build-manifest.json` files across the monorepo
- `.husky/pre-push` hook with project-level change detection

### Stage 1 — Root (current target)

Rakia CLI replaces the Groovy/JS graph walking. Manifests validated against protocol schema. Baselines are git refs (`refs/notes/rakia/baselines`), not Jenkins artifacts — **source of truth: the git object store**, durable and content-addressed. Jenkins becomes a thin shell that calls `rakia ci` instead of reimplementing the graph walk.

**Sprint decomposition:**

| # | Sprint | Scope | Status |
|---|--------|-------|--------|
| **1** | Core engine | `rakia-core` crate: manifest parser, DAG builder, content hasher. Reads existing `build-manifest.json` format. | planned |
| **2** | Git integration | `rakia-brit` crate: brit/gix-native change detection, baseline refs in `refs/notes/rakia/baselines`. Replace shell-out `git diff` with gix object store queries. | planned |
| **3** | CLI + Jenkins bridge | `rakia-cli` binary: `rakia ci --changed-since=<ref>` outputs the build plan. Jenkins calls rakia instead of reimplementing the graph. Pre-push hook calls rakia instead of its own detection. | planned |
| **4** | Attestation foundation | `rakia-attest` crate: produce `BuildAttestationContentNode` for each build step. Store alongside artifact. Wire into brit's attestation surface. | planned |
| **5** | Reach-aware promotion | Deployment targets mapped to reach levels. Promotion from alpha→staging→production is reach-elevation with governance requirements read from the parent EPR. | planned |

### Stage 2 — Canopy (future)

P2P build dispatch via libp2p. Multiple peers claim and execute build steps. Threshold attestation (N of M diverse peers agree). Jenkins is one builder among many.

**Prerequisites:** Steward network operational, reproducible builds for Rust/WASM, multi-architecture Tauri builds driving the need.

### Stage 3 — Forest (aspirational)

Self-building: the build system is built by the network it implements. The orchestrator is a coordinator function. Build scheduling is governance-aware. Resource allocation follows stewardship economics. Jenkins is gone.

## Design principles

1. **Manifests are data, not code.** `build-manifest.json` is a declarative description of inputs, outputs, and dependencies. Rakia reads it; rakia doesn't execute arbitrary scripts. The "how to build" lives in executor plugins, not in the manifest.

2. **One graph, three consumers.** The same manifest-driven DAG serves Jenkins CI, the pre-push hook, and future steward builds. No more three systems independently guessing "what changed."

3. **Content-addressed everything.** Input hashes determine cache validity. Output CIDs identify artifacts. Baseline refs are content-addressed. Attestations reference CIDs. Every link is verifiable.

4. **Attestation = governance.** A build attestation is structurally identical to a code review attestation. Both are ContentNodes with agent capability claims. Both accumulate toward reach-elevation thresholds. The build system doesn't invent its own trust model — it uses the protocol's.

5. **Upstream-rebaseable.** No upstream to rebase against (rakia is native), but the principle applies to the *monorepo integration*: rakia is a submodule with a clean API boundary. It doesn't reach into Jenkins internals. Jenkins calls rakia, not the other way around.

6. **Additive migration.** Each sprint produces working software. Jenkins doesn't break. The pre-push hook doesn't break. Shadow mode validates before authority transfers. No flag day.

## How to read the plans

Each plan in this directory follows the [superpowers writing-plans skill](https://github.com/obra/superpowers) format: bite-sized tasks, every step with actual content, TDD-first. They are implementation-ready for someone with Rust experience.

Sprint 1 plan: `2026-04-12-sprint-1-core-engine.md` (forthcoming).

## Relationship to other components

| Component | Relationship |
|-----------|-------------|
| **brit** | Rakia uses brit/gix for git operations. Brit reserves `BuildManifestContentNode` and `BuildAttestationContentNode` in its schema. Rakia implements them. |
| **build-manifest.json** | Rakia reads the 8 existing manifests. The format evolves to become a `BuildManifestContentNode`. |
| **Jenkins orchestrator** | Jenkins becomes a thin caller of `rakia ci`. The PIPELINES map and build-graph.groovy are superseded. |
| **Pre-push hook** | The hook calls `rakia affected` instead of its own change detection. |
| **elohim-storage** | Build attestations are DHT-notarized ContentNodes (source of truth: DHT, projected to storage). Artifacts ARE content-addressed entities — the CID is the identity, not a foreign key pointing elsewhere. |
| **doorway** | Deployment promotion (reach elevation) flows through doorway's existing deployment machinery. |
