# rakia

**Rakia** (רָקִיעַ, "firmament") is a distributed build substrate for the [Elohim Protocol](https://github.com/ethosengine/elohim). It reads declarative build manifests, walks the dependency graph, dispatches work to diverse peers, and produces content-addressed, attested artifacts. The build system as protocol infrastructure — not a script that runs on one machine, but the expanse across which the hosts construct together.

The name comes from Genesis 1:6-8. On Day 2, God creates the rakia — the firmament, the structural expanse that holds the celestial bodies in their places and courses. Peers are stars. The build graph is their constellation. Rakia is the expanse that holds them.

## Why this exists

### The problem: builds are opaque power

53 of the last 96 fix commits in the Elohim Protocol monorepo were build/CI/environment sync failures — not application bugs. Path drift, Dockerfile mismatches, version divergence, workspace boundary leaks. Each failure costs 6-20+ minutes of pipeline wait time.

Root cause: the build system cannot express its own inputs. Jenkinsfiles are imperative scripts pretending to be declarative. Dependencies are discovered at runtime instead of declared. The gap between what the developer's machine knows and what the build environment knows is bridged by trial and error.

Worse: when only one person can build the thing, that's power concentrated through technical obscurity. The build system must be legible to every protocol participant — stewards, contributors, elohim agents, and learners who want to trace a bug report to its source.

### The vision: artifacts as protocol content

Everything in the Elohim Protocol is a [ContentNode](https://github.com/ethosengine/elohim) — learning content, economic events, governance decisions. Build artifacts should be no different. A build manifest is a ContentNode. A build attestation is a ContentNode. An artifact is a ContentNode addressed by CID.

The constellations — build manifests — describe what to construct. The firmament — rakia — is the substrate across which diverse peers execute the work. Attestation follows the same pattern as code review: agent-signed, capability-claimed, accumulating toward governance thresholds. Deployment promotion is reach-elevation — the same governance pattern as merging to main in [brit](https://github.com/ethosengine/brit).

### Six design discoveries from brit

The brit (EPR-applied git) schema session surfaced six principles that govern rakia's design:

1. **Reach IS deployment promotion.** The protocol's 8-level reach enum (`private` → `self` → `intimate` → `trusted` → `familiar` → `community` → `public` → `commons`) maps directly to build artifact lifecycle. A local build is `reach=self`. A CI-passed build is `reach=trusted`. Staging-verified is `reach=community`. Production-deployed is `reach=public`. Promoting a build is a reach-elevation proposal with the same governance surface as a merge.

2. **CI doesn't own governance.** Just as brit reads merge consent requirements from the parent EPR, rakia reads deployment-promotion requirements from the parent EPR. The build system is an executor, not a policy engine. "Can this deploy to production?" is answered by the protocol's reach-change governance, not by a Jenkins approval step.

3. **Baselines belong in git, not CI artifacts.** Pipeline baselines — "what was the last successful build of this component?" — should be git refs or notes-refs: durable, content-addressed, visible to every tool that reads the repo. Not ephemeral Jenkins artifacts that vanish when a post-block fails.

4. **AppSchema trait pattern.** Brit has a generic engine + pluggable app schema (`AppSchema` trait + `ElohimProtocolSchema`). Rakia follows the same pattern: generic build executor + pluggable build manifests. The engine knows how to walk a DAG and dispatch tasks. The schema knows what "build Angular" or "compile Rust" means.

5. **Build attestation = commit attestation.** `brit attest` is the unified attestation surface. A CI system attesting "this build passed" is structurally identical to a reviewer attesting "this code is good." Both produce attestation ContentNodes. Both carry agent capability claims. Both accumulate toward governance thresholds.

6. **Seven-verb pipeline maps to build lifecycle.** The protocol's CLAIM → ENCOUNTER → DEMONSTRATE → WITNESS → BECOME → SETTLE → RENEW pipeline applies: manifests CLAIM what they'll produce, source changes ENCOUNTER the build, CI DEMONSTRATES the build, peers WITNESS the output, artifacts BECOME promoted to higher reach, economic events SETTLE credit, and the next change cycle RENEWS.

## Architecture

### Built from protocol materials

Rakia is not a fork of an existing build system. It is composed from the protocol's own substrate:

| Concern | Source | Notes |
|---------|--------|-------|
| Dependency graph | [petgraph](https://crates.io/crates/petgraph) | Topological sort, parallel execution scheduling |
| Git change detection | [brit](https://github.com/ethosengine/brit) / gix | Native object store access, no shell-out to `git` CLI |
| Content addressing | CIDv1 (SHA-256, DAG-CBOR) | Same addressing as all protocol content |
| Peer dispatch | libp2p request-response | Same transport as protocol's shard/sync protocols |
| Attestation | EPR attestation ContentNodes | Same surface as code review, learning assessment, governance |
| Manifest format | `build-manifest.json` | 8 already exist in the monorepo |
| Async runtime | tokio | Same as doorway, elohim-storage, steward |

### Crate structure (planned)

```
rakia/
  rakia-core/          # DAG builder, content hasher, manifest types, BuildSchema trait
  rakia-executor/      # Local subprocess executor (Stage 0-1)
  rakia-peer/          # P2P task dispatch via libp2p (Stage 2+)
  rakia-attest/        # Build attestation ContentNode production
  rakia-cli/           # CLI binary: rakia build, rakia ci, rakia attest
  rakia-brit/          # brit/gix integration: change detection, baseline refs
```

### The BuildSchema trait

Following brit's `AppSchema` pattern:

```rust
/// The generic build engine. Knows how to walk a DAG and dispatch tasks.
/// Does NOT know what "build Angular" means — that's the schema's job.
pub trait BuildSchema {
    /// The manifest type this schema understands
    type Manifest: DeserializeOwned;

    /// Parse a manifest file into the typed representation
    fn parse_manifest(path: &Path) -> Result<Self::Manifest>;

    /// Extract the dependency edges from a manifest
    fn dependencies(manifest: &Self::Manifest) -> Vec<DependencyEdge>;

    /// Compute the content hash for a build step's inputs
    fn hash_inputs(step: &BuildStep, repo: &gix::Repository) -> Result<ContentHash>;

    /// Execute a build step (locally or via peer dispatch)
    fn execute(step: &BuildStep, context: &BuildContext) -> Result<BuildOutput>;
}

/// The Elohim Protocol's build schema — knows about Angular, Rust, WASM, Docker
pub struct ElohimBuildSchema;
impl BuildSchema for ElohimBuildSchema { /* ... */ }
```

## Four-stage arc

Rakia follows the [P2P-native build system roadmap](https://github.com/ethosengine/elohim/blob/dev/genesis/plans/2026-03-20-p2p-native-build-system-roadmap.md):

| Stage | Name | What changes |
|-------|------|--------------|
| **0** | Seed | Current state: Jenkins orchestrator reads `build-manifest.json` files, shadow-mode DAG walker |
| **1** | Root | Rakia CLI replaces Jenkins graph walking. Manifests are ContentNode schemas. Baselines are git refs. Single attester (Jenkins or steward). |
| **2** | Canopy | Peers claim and execute builds. Multiple attesters. Threshold verification. Jenkins is one builder among many. |
| **3** | Forest | Self-building: rakia itself is built by the network it implements. Jenkins is gone. |

Stage 1 is the current target. See `docs/plans/` for sprint decomposition.

## Existing foundation

Rakia doesn't start from zero. The monorepo already has:

- **8 `build-manifest.json` files** declaring inputs, steps, dependencies, and deployment targets
- **A DAG walker** (`genesis/orchestrator/build-graph.groovy`) that discovers manifests, computes staleness, and detects divergence from the legacy algorithm
- **A working orchestrator** (`genesis/orchestrator/Jenkinsfile`) with per-pipeline baselines, topological execution ordering, and concurrent build deduplication
- **A pre-push hook** (`.husky/pre-push`) with change detection that will eventually share rakia's graph walker

Rakia's job is to extract the declarative core from these implementations into a proper Rust crate that all three consumers (CI, pre-push, steward) can invoke.

## Relationship to brit

Brit is the covenant on git. Rakia is the firmament for builds. They share:

- The **reach** model (deployment promotion = reach elevation)
- The **attestation** surface (build attestation = commit attestation)
- The **AppSchema** trait pattern (generic engine + pluggable schema)
- The **ContentNode** type system (brit reserves `BuildManifestContentNode` and `BuildAttestationContentNode` in its schema, rakia implements them)
- The **gix** substrate (rakia uses brit/gix for change detection and baseline refs)

## License

Dual-licensed under [Apache 2.0](LICENSE-APACHE) and [MIT](LICENSE-MIT), at your option.
