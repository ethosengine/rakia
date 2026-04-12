# Composition Model

How rakia, brit, the protocol schemas, and the storage/steward infrastructure fit together.

## The Four Sources

Rakia is composed from four sources. It invents nothing that a lower layer already provides.

```
                  ┌─────────────────────────────────┐
                  │     Protocol Schemas             │
                  │  elohim/sdk/schemas/v1/          │
                  │                                  │
                  │  ContentNode types               │
                  │  Reach enum (8 levels)           │
                  │  Attestation format              │
                  │  BuildManifest schema            │
                  │  BuildAttestation schema         │
                  │  BuildSchema meta-schema         │
                  └──────────┬──────────────────────┘
                             │ defines
                             v
                  ┌─────────────────────────────────┐
                  │     Brit  (covenant on git)      │
                  │  ethosengine/brit                │
                  │                                  │
                  │  gix object store access         │
                  │  Change detection (diff)         │
                  │  Notes-ref API (baselines)       │
                  │  Pillar trailers on commits      │
                  │  Attestation surface             │
                  │  Reach-per-ref model             │
                  │  ContentNode adapter (Phase 2+)  │
                  └──────────┬──────────────────────┘
                             │ provides git primitives
                             v
                  ┌─────────────────────────────────┐
                  │     Rakia  (firmament)           │
                  │  ethosengine/rakia               │
                  │                                  │
                  │  Schema-validated manifests      │
                  │  DAG builder + walker            │
                  │  Content hashing                 │
                  │  CLI (ci, affected, build)       │
                  │  Local executor                  │
                  │  Attestation production          │
                  └──────────┬──────────────────────┘
                             ^
                             │ swarm, discovery, protocols
                  ┌──────────┴──────────────────────┐
                  │  Storage / Steward Infrastructure│
                  │  elohim-storage, steward/node    │
                  │                                  │
                  │  libp2p swarm + discovery        │
                  │  Peer tracking                   │
                  │  Request-response codecs         │
                  │  ContentNode storage API         │
                  │  NAT traversal (relay, DCUTR)    │
                  └─────────────────────────────────┘
```

## Rules of Composition

### 1. Rakia never talks to git directly

All git operations go through brit/gix. Change detection, baseline refs, object hashing — brit provides the API. This means rakia automatically benefits from brit's protocol enrichment (pillar trailers, reach-per-ref, ContentNode adapters) without rakia reimplementing any of it.

### 2. Rakia never invents types the schema doesn't own

Every type rakia uses — BuildManifest, BuildAttestation, BuildStep, reach levels, attestation format — is defined in the protocol schema first. Rust types are generated from or validated against the schema. If a field isn't in the schema, it doesn't exist in rakia.

### 3. Rakia never invents its own attestation format

Build attestation uses the same format and accumulation model as brit's code review attestation. A build attestation is a ContentNode with agent capability claims. It accumulates toward governance thresholds the same way review approvals do. The only difference is the attestation *content* (build results vs. review opinion), not the attestation *structure*.

### 4. Rakia never builds its own P2P layer

When rakia needs to dispatch builds to peers (Stage 2+), it uses the same libp2p swarm, discovery, and request-response infrastructure that elohim-storage and steward/node already build. New protocols (`/rakia/claim/`, `/rakia/dispatch/`, `/rakia/result/`) on the existing network, not a new network.

### 5. Schema changes flow downward

```
Protocol Schema changes
  -> regenerate Rust types in rakia-core
  -> regenerate brit ContentNode adapters
  -> regenerate TypeScript types in storage-client
```

A schema change is a protocol change. It flows to all consumers simultaneously. No consumer lags behind because it has hand-rolled types.

## Submodule Topology

```
rakia/                          (ethosengine/rakia)
  elohim/
    brit/                       (submodule -> ethosengine/brit)
      schemas/
        elohim-protocol/v1/     (vendored protocol schemas — brit's copy)
  schemas/
    elohim-protocol/            (vendored from elohim/sdk/schemas/v1/)
```

Both rakia and brit vendor the protocol schemas. This is intentional: each repo must be independently buildable and testable. Schema versions are pinned per vendoring — updating is an explicit act, not a surprise.

In the monorepo (`elohim/`), both rakia and brit sit side by side:

```
elohim/
  brit/                         (submodule -> ethosengine/brit)
  rakia/                        (submodule -> ethosengine/rakia)
    elohim/
      brit/                     (rakia's own submodule ref to brit)
  sdk/
    schemas/v1/                 (authoritative protocol schemas)
```

The monorepo's `elohim/sdk/schemas/v1/` is the **authoritative source**. Both vendored copies derive from it. A CI check (eventually rakia itself) validates that vendored schemas match the authoritative source.

## Parallel Track Co-evolution

Brit and rakia evolve independently. Neither blocks the other. But each brit phase unlocks rakia capability:

| Brit phase | What rakia gains |
|---|---|
| **Phase 1** (current: trailers + validation) | Attestation trailers work. rakia-attest can produce brit-compatible attestations. |
| **Phase 2** (ContentNode adapter) | Manifests become ContentNodes. rakia can publish BuildManifestContentNode to storage. |
| **Phase 3** (libp2p transport) | rakia-peer can share transport with brit fetch protocol. Manifest distribution over P2P. |
| **Phase 4** (per-branch READMEs) | Build status per branch. "This branch's build is attested at reach=trusted." |
| **Phase 5** (DHT announcement) | Build manifests discoverable via DHT. Peers find manifests to build without central coordination. |
| **Phase 6** (fork governance) | Forked build manifests with independent stewardship. Community build recipes diverge and reconverge. |

Each row is an opportunity, not a dependency. Rakia Sprint 1-4 needs only brit Phase 1 (which is already complete). Stage 2 benefits from brit Phase 2-3. Stage 3 benefits from Phase 5-6.

## The Reach Bridge

Reach is the concept that bridges brit and rakia most directly:

**In brit:** reach is per-ref. A branch at `reach=trusted` means its content is visible to trusted peers. Merging to main is reach-elevation from `trusted` to `public`.

**In rakia:** reach is per-artifact. A build at `reach=self` is a local build. At `reach=trusted` it's CI-verified. At `reach=community` it's staging-verified. At `reach=public` it's production-deployed.

**The bridge:** promoting a build from staging to production is the same governance act as merging to main. Both are reach-elevation proposals. Both require attestation accumulation. Both flow through the protocol's governance surface (qahal), not through a CI approval button.

This is why rakia and brit share an attestation format — the governance system doesn't need to distinguish "this is a code review approval" from "this is a build verification." Both are witnessed claims that accumulate toward a reach threshold.
