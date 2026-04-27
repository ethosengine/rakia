# Rakia as Brit-Attestation Executor — Design

**Date:** 2026-04-27
**Status:** Approved (brainstorm)
**Author:** Matthew Dowell + Claude Opus 4.7
**Supersedes:** none — extends `docs/plans/build-attestation-integration.md`
**Companion specs:** `elohim/brit/docs/specs/2026-04-27-build-contract-before-push-design.md`, `genesis/docs/superpowers/specs/2026-04-27-jenkins-as-brit-attestation-producer-design.md`

## TL;DR

Rakia is the runtime that consumes the build/compute contract brit produces. It executes the BUILD steps, queries the registry to verify SKIP claims, writes BuildAttestation/DeployAttestation/ValidationAttestation back into brit's refs, and handles the executor-side concerns brit deliberately doesn't own (registry presence, deploy-as-graph-node manifest semantics, cross-pipeline artifact resolution). This spec extends the existing `docs/plans/build-attestation-integration.md` with the architectural details a perfect CI/CD predictor needs and the originating incident's lessons surface.

## 1. Problem

The existing `build-attestation-integration.md` plan establishes that rakia stops owning build state and reads brit attestations as the source of truth. What that plan does NOT specify, and what the 2026-04-27 brainstorm surfaces:

- How `plan_from_changes` becomes attestation-aware (not just glob-affected)
- How deploy steps are first-class graph nodes (not stages inside build pipelines)
- How cross-pipeline artifact dependencies resolve when source-step renames happen
- How registry presence is verified (Harbor today, peer storage tomorrow) and what offline/strict modes mean
- How the executor loop handles partial failures, in-flight steps, and re-walks
- How the executor writes ValidationAttestations on failure for downstream attribution

This spec fills those gaps. It assumes Phase 2A primitives (BuildAttestation/DeployAttestation/ValidationAttestation) are shipped and Phase 2B (planner + verifier) is in design. Rakia consumes both.

## 2. The 12-concern matrix — rakia's portion

From the brit harvest spec §3, rakia owns or partially owns:

| Concern | Rakia's role |
|---|---|
| 5. Registry presence | Rakia runs the actual registry query. brit attestation says "was it produced," rakia answers "does it still exist." |
| 6. Deploy as graph node | Rakia's manifest schema declares deploy steps. `rakia_core::constellation` resolves them as first-class nodes. |
| 10. Trigger provenance | Rakia executor records cause (webhook, manual, cascade) into the BuildAttestation it writes. |
| 11. Concurrency / abort semantics | Rakia handles in-flight steps as a third stale state; partial outputs recorded so re-walks are idempotent. |
| 9. Cross-pipeline artifact dependencies | Rakia compose-time resolves `inputs.upstream: [{kind, repo}]` to producing steps; injects resolved upstream `outputCid` into current step's `inputsHash`. |

Brit owns concerns 1, 2, 3, 4, 7, 8, 12 via the attestation primitives + planner.

## 3. Architecture

### 3.1 Layered responsibility

```
Developer / CI                         brit-cli                       rakia executor
─────────────────                      ────────                       ──────────────
brit plan --since X      ─────────►   read manifests
                                      walk graph
                                      consult attestations
                                      output BuildPlan JSON
                                                                      ◄──── consume plan
                                                                      for each step.verdict:
                                                                        BUILD: invoke build
                                                                        SKIP:  verify registry
                                                                        DEPLOY: kubectl apply
                                                                      
                                                                      after each step:
brit build-ref build put ◄─────────   write attestation               shell out to brit-cli
                                                                      
brit verify --post       ─────────►   read attestations
                                      validate plan satisfaction
                                      exit 0 / 1
```

Rakia is the only thing that knows: how to actually run a `cargo build`, how to push to Harbor, how to apply a kubectl manifest, how to query the registry for image presence. Brit knows nothing of these — it deals only in JSON, hashes, and refs.

### 3.2 Manifest schema additions

`build-manifest.json` gains deploy step capability and artifact-keyed cross-pipeline deps. The schema source of truth lives in `rakia_core/schemas/build-manifest.schema.json`.

```json
{
  "manifestVersion": "1.0",
  "pipeline": "elohim-edge",
  "steps": {
    "cargo-build-doorway": {
      "inputs": {
        "sources": ["doorway/doorway-service/src/**", "doorway/doorway-service/Cargo.toml"],
        "buildProcess": ["doorway/doorway-service/Dockerfile", "elohim/holochain/Jenkinsfile"]
      },
      "outputs": {
        "primary": {
          "kind": "container-image",
          "repo": "ethosengine/elohim-doorway"
        }
      }
    },
    "build-edge-image": {
      "inputs": {
        "sources": ["elohim/holochain/edgenode/**"],
        "buildProcess": ["elohim/holochain/Jenkinsfile"],
        "upstream": [
          { "kind": "container-image", "repo": "ethosengine/elohim-doorway" },
          { "kind": "container-image", "repo": "ethosengine/elohim-storage" },
          { "kind": "happ-bundle",     "repo": "ethosengine/elohim-happ" }
        ]
      },
      "outputs": {
        "primary": {
          "kind": "container-image",
          "repo": "ethosengine/elohim-edge"
        }
      }
    },
    "deploy-alpha": {
      "inputs": {
        "sources": [
          "genesis/orchestrator/manifests/**",
          "genesis/orchestrator/environments/alpha.env"
        ],
        "buildProcess": [],
        "upstream": [
          { "kind": "container-image", "repo": "ethosengine/elohim-edge" }
        ]
      },
      "outputs": {
        "targetState": {
          "kind": "deploy-attestation",
          "environment": "alpha",
          "healthCheck": "https://alpha-edge.elohim.host/health"
        }
      },
      "executor": {
        "kind": "kubectl-apply",
        "namespace": "elohim-alpha",
        "manifestGlob": "genesis/orchestrator/manifests/**"
      }
    }
  }
}
```

Three changes from today's schema:

1. **`outputs.primary.kind` is open enum.** `container-image | npm-tarball | hApp-bundle | static-site-bundle | ...`. The `(kind, repo)` pair is the cross-manifest contract.
2. **`inputs.upstream` is artifact-keyed**, not name-keyed. No string ref to `<pipeline>:<step>`. The composer resolves "who produces `(container-image, ethosengine/elohim-doorway)`?" by reverse-indexing all manifests' `outputs.primary` blocks. Rename `cargo-build-doorway` → `build-doorway-binary` and downstream still resolves correctly because nothing references the step name.
3. **Deploy steps have `outputs.targetState` instead of `outputs.primary`.** TargetState resolves to a DeployAttestation, not a registry artifact. Executor block declares how to perform the deploy (`kubectl-apply`, `helm-install`, `tauri-side-load`, ...).

### 3.3 `inputsHash` resolution

The hash is computed at plan time, before any build runs. Canonical sequence (the JSON is the canonicalization input; sort and concatenate):

```
{
  "sources":      [ {"path": "doorway/doorway-service/src/main.rs", "sha256": "..."}, ... ],   // sorted by path
  "buildProcess": [ {"ref":  "elohim/holochain/Jenkinsfile",         "sha256": "..."}, ... ],   // sorted by ref
  "upstream":     [ {"kind": "container-image",
                     "repo": "ethosengine/elohim-doorway",
                     "outputCid": "bafkrei..."},
                    ... ]                                                                         // sorted by (kind, repo)
}
```

`outputCid` for upstream is resolved by:

1. Find the producing step via `(kind, repo)` reverse lookup across all manifests.
2. Compute that step's `inputsHash` recursively (cached during the same plan walk).
3. Look up the matching BuildAttestation: `brit build-ref build get --step <upstream-step> --inputs-hash <upstream-hash>`.
4. Use the attestation's `outputCid` as the value for the current step.

If the upstream step is itself BUILD (no matching attestation), the current step is also BUILD — the upstream `outputCid` is unknown until the upstream actually builds. The plan annotates this as `reason: "upstream-needs-build"`.

This is concern #4 (upstream-artifact identity) baked in. The Merkle DAG property follows: any change to upstream sources/buildProcess produces a different upstream `inputsHash` → different upstream `outputCid` (after build) → different downstream `inputsHash` → downstream is also stale. Walks always cascade correctly.

## 4. Registry-presence oracle

Brit's BuildAttestation answers "this artifact was produced at builtAt." Rakia's registry oracle answers "does the artifact still exist now."

### 4.1 Modes

| Mode | Behavior | When used |
|---|---|---|
| `--offline` (default for dev laptop) | Trust attestation `outputCid` without verifying. Annotate plan as "registry not verified." | Developer laptop, Eclipse Che, sandbox |
| `--registry` (default for CI executor) | Verify each `outputCid` exists via registry API (`docker manifest inspect` for container-images; `npm view` for tarballs; `hc dna info` for hApp-bundles). | Jenkins, ci-builder pod, peer's elohim-node |
| `--strict-rebuild` | Ignore attestations entirely. Plan predicts full rebuild. | Smoke test, Harbor empty scenario, "what would a fresh setup do?" |

### 4.2 Registry adapter trait

```rust
// rakia_core/src/registry.rs (new)
pub trait Registry: Send + Sync {
    fn artifact_kind(&self) -> &'static str;
    fn has_artifact(&self, repo: &str, output_cid: &str) -> Result<bool, RegistryError>;
    fn promote_tag(&self, repo: &str, output_cid: &str, tag: &str) -> Result<(), RegistryError>;
}

pub struct HarborRegistry { /* config */ }
impl Registry for HarborRegistry { /* ... */ }

pub struct NpmRegistry { /* config */ }
impl Registry for NpmRegistry { /* ... */ }

pub struct PeerStorageRegistry { /* config — for Phase 5+ peer storage */ }
impl Registry for PeerStorageRegistry { /* ... */ }
```

The `kind` enum from manifest `outputs.primary.kind` selects the registry. Open enum — new artifact kinds register a new Registry implementor. This is the seam for moving from Harbor (centralized) to peer storage (P2P) without any change to plan/verify/execute logic.

### 4.3 Divergence between local plan and CI plan

Local `--offline` plan and CI `--registry` plan can disagree by exactly one verdict per step: "I have a matching attestation but registry has GC'd the artifact." This is a Harbor TTL issue, not a planner bug. CI plan output annotates: `verdict: build, reason: "attestation matched but registry missing outputCid; rebuild"`. Developer's local plan said SKIP; CI's plan says BUILD. The divergence is documented and observable.

## 5. The executor loop

Rakia executor (or a thin Jenkins wrapper invoking the same logic) runs:

```
plan = brit plan --since refs/notes/brit/build-baselines/__global__ --registry
brit verify --plan plan.json --strict || abort

for step in topo-order(plan.steps):
    if step.verdict == "skip":
        # double-check registry presence (brit verify --strict already did, but defense-in-depth)
        if not registry.has_artifact(step.outputs.primary.repo, step.expectedOutputCid):
            mark step "build" instead, log warning
        else:
            log "SKIP: <step> already produced as <cid>"
            continue
    
    if step.verdict == "build":
        result = execute_build_step(step)
        if result.success:
            attestation = make_build_attestation(step, result.outputCid, hardwareProfile, ...)
            brit build-ref build put attestation
        else:
            attestation = make_validation_attestation(step, "failed", result.error, ...)
            brit build-ref validation put attestation
            abort  # fail-fast
    
    if step.verdict == "deploy":
        upstream_cid = resolve_upstream_artifact(step)
        result = execute_deploy_step(step, upstream_cid)
        if result.success:
            attestation = make_deploy_attestation(step, upstream_cid, environment, healthCheckResult, ...)
            brit build-ref deploy put attestation
        else:
            attestation = make_validation_attestation(step, "deploy-failed", result.error, ...)
            brit build-ref validation put attestation
            abort

brit verify --post --strict || error "post-execution verify failed; investigate"
push refs/notes/brit  # publish attestations
```

### 5.1 In-flight handling

If the executor crashes mid-build, no BuildAttestation is written. Next walk sees the step still as BUILD (no satisfying attestation). The system is naturally idempotent — there's no "partial state" to clean up because brit's source of truth is "did the attestation get written or not."

In-flight detection (for live progress visibility, not correctness): the executor optionally writes a `BuildInProgressAttestation` (transient, not part of Phase 2A schema; deferred to a later phase) at start. If found by the next walk and timed out, it's treated as BUILD; if found and recent, it's treated as "wait or take over." This is operational telemetry, not correctness — the correctness path is "no BuildAttestation = do the build."

### 5.2 Trigger provenance

The BuildAttestation's `agentId` field is the executor's signing key. For attribution, rakia adds optional fields under a `trigger` block:

```json
{
  ...,
  "trigger": {
    "kind": "webhook | manual | cascade | scheduled",
    "cause": "github-push edfe5c57 by mbd06b@gmail.com",
    "parentBuildCid": "bafkrei..."  // for cascade
  }
}
```

These are advisory — they don't affect plan walks, but they're invaluable for failure attribution and shefa credit assignment. Schema-reserved field; not yet in Phase 2A's BuildAttestationContentNode definition. Rakia harvest spec proposes adding it; brit Phase 2B can absorb it before shipping.

## 6. Validation taxonomy split (rakia vs brit)

Brit's `brit verify` (per harvest spec §5.2) handles structural validation: schema, graph composition, name parity, glob coverage, attestation coverage, plan staleness.

Rakia's `rakia verify` (or invoked as `brit verify --strict --shell-rakia`) adds executor-side validations:

| Check | Why rakia owns it |
|---|---|
| Registry presence | Requires network + Harbor credentials |
| Deploy currency | Requires reading DeployAttestation + comparing to live cluster state |
| Toolchain availability | Requires checking local `cargo --version`, `node --version`, etc. — needs to run on a representative executor |
| Container builder reachability | Requires Docker daemon / podman socket |
| Manifest reachability for kubectl-apply | Requires the deploy executor's kubeconfig to resolve the cluster |

These are runtime concerns. They live in rakia because they need executor context. brit verify shells out to rakia verify when `--strict` is requested.

## 7. Cross-pipeline name-rename insulation

The artifact-keyed `inputs.upstream` schema is the rename insulation primitive. Practical consequences:

- **Step rename within a pipeline** (`cargo-build-doorway` → `build-doorway-binary`): downstream is unaffected because deps reference `(kind, repo)`, not step name. Brit-cli has the new step's local name in BuildPlan output but downstream resolution is unchanged.
- **Pipeline rename** (`elohim-edge` → `elohim-edgenode`): manifest's top-level `pipeline:` field changes. Downstream that referenced this manifest indirectly via its outputs is unaffected (still resolves by `(kind, repo)`). The qualified step name in BuildPlan changes; consumers reading plan JSON need to update if they hard-coded the old qualified name. Caught at PR time by `brit verify` if any test golden references the old name.
- **Output `repo` rename** (`ethosengine/elohim-doorway` → `ethosengine/elohim-doorway-rs`): the contract DOES break, intentionally — downstream `inputs.upstream` must update to match. This is the authoring touch-point that's unavoidable; same PR as the rename.
- **Adding a new artifact `kind`**: register a new Registry implementor in rakia, add the value to the kind enum (open enum, no schema bump). New manifests can use it immediately.

## 8. Migration order

Per the Phase 2A consumer note and the brit harvest spec §7, migration is staged:

1. **Producer-only.** Existing CI executors shell `brit build-ref build put` after each successful step. Rakia's planning still uses the legacy `pipeline-baselines.json` baseline but writes attestations alongside. No behavior change. Verifies that attestation generation works.
2. **Consumer.** Rakia's `plan_from_changes` is extended to consult attestations for SKIP. Per-pipeline opt-in flag (e.g., `useAttestationsForSkip: true` in manifest). Roll out one pipeline at a time. Existing baseline fallback for cold-start.
3. **Authoritative.** Legacy `pipeline-baselines.json` and `build-state.json` are removed. brit refs are sole source of truth. `brit plan` is the only planner.

Each stage independently shippable. Stage 2 catches divergence between attestation-driven and baseline-driven plans before stage 3 is risky.

## 9. Open questions / explicit non-goals

**Open:**

- **`(kind, repo)` ambiguity policy.** What if two manifests legitimately produce the same `(kind, repo)` (e.g., two pipelines build the same image with different feature flags)? Recommend: forbid by default, allow override via `outputs.primary.variant: "feature-x"` to disambiguate. Phase 2B brit-verify enforces uniqueness; rakia respects override.
- **Deploy step `executor` block schema.** Today proposed as `kind: kubectl-apply | helm-install | tauri-side-load`. Each kind has different config requirements. Recommend an open trait + per-kind sub-schema; rakia executor selects implementor at run time.
- **In-flight attestation type.** Mentioned in §5.1 as deferred. Worth opening a Phase 2C sub-spec to design `BuildInProgressContentNode` if operational visibility becomes a pain point.
- **Multi-environment promotion.** A successful deploy to alpha doesn't auto-promote to staging/prod. The mechanism is "deploy step for staging exists in manifest, plan walks it, plan verdict says 'deploy needed' if alpha's `outputCid` differs from staging's." Promotion = re-running the plan after a successful upstream deploy. Reach gating (per `build-attestation-integration.md` §Reach Gating) layers on top.

**Explicit non-goals:**

- Replacing brit. Rakia remains a consumer of brit primitives.
- Designing the libp2p / DHT path for attestations. That's brit Phase 5+.
- Replacing Jenkins. Jenkins becomes a thin attestation producer + plan executor; see companion Jenkins design spec.
- Reach promotion governance DSL.
- Economic event emission for compute-expended (shefa credit on attestation).

## 10. Cross-references

- **Existing plan (this spec extends):** `docs/plans/build-attestation-integration.md`
- **Brit master design:** `../brit/docs/specs/2026-04-12-brit-design.md`
- **Brit Phase 2A (substrate):** `../brit/docs/plans/phases/phase-2a-build-attestation-primitives.md`
- **Brit Phase 2B (planner + verifier — companion harvest spec):** `../brit/docs/specs/2026-04-27-build-contract-before-push-design.md`
- **Brit-graph + rakia MVP:** `../../docs/superpowers/specs/2026-04-19-brit-graph-rakia-mvp-design.md` (parent repo)
- **Jenkins harvest companion:** `genesis/docs/superpowers/specs/2026-04-27-jenkins-as-brit-attestation-producer-design.md`

## 11. Done criteria

For this spec to be considered "designed":

1. Approved.
2. Manifest schema additions (`outputs.primary.kind`, `inputs.upstream: [{kind, repo}]`, deploy steps with `outputs.targetState` + `executor`) added to `rakia_core/schemas/build-manifest.schema.json`.
3. Registry trait specified in `rakia_core/src/registry.rs`; HarborRegistry implementor stubbed.
4. `inputsHash` canonicalization documented + implemented in `rakia_core/constellation/`.
5. Executor loop pseudocode promoted to a `rakia_executor` crate stub (or extension to `rakia-cli`).
6. Migration order ratified with brit Phase 2B and Jenkins companion specs.
