# Stage 2: Canopy — Diverse Peers Build

**Status:** Future — depends on Stage 1 completion + steward network operational
**Capability unlocked:** Build diversity. No single builder is trusted. Artifacts are network-verified.

## Vision

A build manifest arrives at a peer with matching hardware and toolchain. That peer builds, attests, and publishes. Multiple peers build the same manifest independently. Their attestations accumulate. When enough diverse peers agree — threshold attestation — the artifact reaches `reach=public` and is network-verified for distribution.

Jenkins is one builder among many. It has no special status. Its attestation counts the same as any other peer's.

## What Changes from Stage 1

| Stage 1 (Root) | Stage 2 (Canopy) |
|---|---|
| One builder (Jenkins or steward) | Multiple builders (any peer with capability) |
| One attestation per build | N of M diverse attestations |
| `reach=trusted` is the ceiling | Artifacts can reach `public` through attestation threshold |
| Local subprocess execution | P2P task dispatch via libp2p |
| Baselines in git refs | Baselines in git refs (unchanged) |
| Manifests on filesystem | Manifests published to DHT on commit |

## Key Components

### rakia-peer crate

P2P task dispatch using the same libp2p infrastructure as elohim-storage and steward/node. Not a new network — a new protocol on the existing network.

- **Build claim protocol:** `/rakia/claim/1.0.0` — peer announces capability to build a manifest
- **Build dispatch protocol:** `/rakia/dispatch/1.0.0` — request a peer to execute a build step
- **Result protocol:** `/rakia/result/1.0.0` — peer returns attested build output
- Same 4-byte BE length + MessagePack framing as existing shard/sync protocols

**Every dispatch runs on someone's machine — so claim and dispatch carry a compute envelope.**
Derived from the 2026-08-29 devworkspace OOM (one hot `rustc` + seven linkers; the container's
`memory.oom.group=1` turned a single OOM into a whole-workspace restart). The genesis and the
field-by-field mapping are in the monorepo backlog entry
`genesis/data/timeline/backlog/2026-08-29-compute-envelope-virtual-peer-contract.md`
(`epr:compute-envelope-virtual-peer-contract`); the governance side is
`epr:alpha-test-bench-compute-envelope` and the value side `epr:rea-compute-commitment-primitive`.
The three protocols each carry one half of the contract:

- `/rakia/claim` — the **provider's envelope**: what the peer consents to lend (`memory_Mi`,
  `cpu_m`, disk, egress, wall-clock window — the same units as
  `genesis/data/rakia/compute-capacity.json` `stewardCommitments[].limits`) and its **protected
  set** (its own conductor, storage, family sessions — declared, never inferred).
- `/rakia/dispatch` — the **step's requirement** (`buildExecutor.envelope`: peak memory, jobs —
  note `buildExecutor` is `additionalProperties: false`, so this is a schema-version bump, not a
  free extension) and the **recipient's shed order** (what the step can lose first: compile
  trees before caches before state).
- `/rakia/result` — the **reciprocity ledger**: a shed or a breach is an `EconomicEvent`
  `bounded_by` the `delegates-compute` commitment between provider and recipient; "I had to
  defer" is a `FeedbackSignal`. Default accrues on-chain, not in a builder log.

Mechanically the provider runs each dispatched step in its own cgroup sub-tree with
`memory.max` = the envelope and `oom.group=1` *inside* it (group-kill is correct at the guest
boundary and wrong at the host boundary) — the household mesh proves that rung first
(`ram-guard` + `hc-mesh.sh`, rung (a) of the backlog entry). A builder that ignores its envelope
fails the mastery gate below the same way an inconsistent attester does.

### Threshold attestation

N of M diverse peers must attest before an artifact's reach can be elevated. Diversity means:
- Different hardware profiles (not just N VMs on the same cloud)
- Different operating systems where applicable
- Different geographic locations (when the network is large enough)

Attestation doesn't require bit-identical reproducibility. Two peers producing different output CIDs for the same inputs is *information*, not failure. It means the build isn't deterministic — worth knowing, not worth blocking on.

### Builder reputation

Follows the same stewardship affinity model as content stewardship:
- **Mastery gate:** a peer must demonstrate build capability (successful builds, consistent attestations) before its attestation counts toward thresholds
- **Affinity lifecycle:** sustained curation acts build standing; attention alone doesn't increase affinity
- No token incentive for building — that path leads to the Tea Protocol spam problem

### Manifest publication

Manifests graduate from filesystem to DHT. A commit that changes a `build-manifest.json` publishes the updated `BuildManifestContentNode` to the DHT. Peers subscribe to manifest feeds for projects they steward.

## Prerequisites

- Stage 1 complete (schema-validated manifests, attested builds, CLI, baseline refs)
- Steward network operational with sufficient peers
- Reproducible builds for at least Rust and WASM targets
- brit Phase 2 (ContentNode adapter) for manifest-as-ContentNode
- elohim-storage P2P infrastructure stable (swarm, discovery, peer tracking)
- Per-guest compute envelopes proven on the household mesh (cgroup sub-tree per peer, `ram-guard` shedding guests by peer id) — `epr:compute-envelope-virtual-peer-contract` rung (a)

## Sprint Sketch (to be decomposed when Stage 1 nears completion)

1. **rakia-peer foundation** — claim/dispatch/result protocols on existing libp2p swarm
   - claim carries the provider envelope + protected set; dispatch carries the step requirement + shed order; result carries sheds/breaches as `bounded_by` events (see *compute envelope* above)
2. **Multi-builder orchestration** — same manifest built by N peers, results collected
3. **Threshold attestation** — N of M agreement logic, diversity requirements
4. **Builder reputation** — capability claims, mastery gate, affinity tracking
5. **Manifest DHT publication** — filesystem -> DHT on commit, peer subscription
6. **Reach elevation governance** — deployment promotion as governance proposal, not CI approval step

## Brit Integration Points Unlocked

- **brit Phase 2 (ContentNode adapter):** manifests become ContentNodes that can be stored, fetched, and subscribed to
- **brit Phase 3 (libp2p transport):** rakia-peer can share transport with brit's fetch protocol
- **brit attestation trailers:** multi-peer attestations accumulate as trailer chains or linked ContentNodes

## Inspirations

- **Guix reproducible builds + P2P substitutes** (NLnet-funded): closest prior art for peer-built + peer-distributed packages
- **Radicle CI broker:** P2P attestation of build results
- **in-toto attestation format:** supply chain attestation data model — rakia's BuildAttestationContentNode should be compatible
- **SLSA levels:** Stage 2 targets SLSA Level 2 (build service + provenance) moving toward Level 3 (hardened builds)
