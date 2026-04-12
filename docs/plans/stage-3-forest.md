# Stage 3: Forest — The Application Builds Itself

**Status:** Aspirational — depends on Stage 2 operational + elohim agent layer + governance gateway
**Capability unlocked:** The application tends its own infrastructure. The build system is legible, diverse, and self-governing.

## Vision

Rakia itself is built by the network it implements. A new version of elohim-storage is a manifest ContentNode that gets built, attested, and distributed through the same protocol it runs on. The build system is inside the system — the forest grows from its own soil.

Jenkins is gone. Not deprecated, not optional — unnecessary. The network provides what Jenkins provided: scheduling, execution, attestation, artifact distribution, and deployment governance. But the network does it without a single point of control.

## What Changes from Stage 2

| Stage 2 (Canopy) | Stage 3 (Forest) |
|---|---|
| Jenkins is one builder among many | Jenkins is gone |
| Build scheduling by whoever claims first | Governance-aware scheduling (qahal) |
| Resource allocation by capability matching | Stewardship economics (shefa) |
| Build graph readable via CLI | Build graph navigable in the app (lamad) |
| Humans trigger deployments | Elohim agents participate in build governance |

## The Three Pillars in Build Governance

Stage 3 is where the three-pillar coupling becomes fully realized in the build system:

### Lamad (knowledge)
- The build graph is navigable content in the app
- Non-developers can trace a bug report to the exact artifact, its source, its build recipe, and its attestations
- Build health is a learning signal — patterns of failure teach the network about its own infrastructure

### Shefa (value)
- Resource allocation for builds follows stewardship economics
- Peers who contribute compute are recognized through the same economic events as content contributors
- Build capacity is a stewarded resource — not infinite, not free, not captured

### Qahal (governance)
- Build scheduling is governance-aware — who gets priority, who can deploy, what thresholds apply
- Deployment promotion is a formal governance proposal — same mechanism as any other reach-elevation
- The constitutional layer can set build policy (e.g., "all production deployments require attestation from at least 3 distinct hardware profiles")

## Elohim Agent Role

Elohim agents are the natural auditors of the build system:

- **Observer:** monitor build attestations, detect divergence between peers, flag anomalies
- **Discerner:** compare build evidence against manifest claims — did the build actually test what it said it would?
- **Narrator:** tell honest stories about build health — "this artifact has been attested by 5 peers on 3 architectures, all tests passing, no divergence in 12 builds"

Agents don't control the build system. They provide the intelligence layer that makes the build system's behavior legible to humans who aren't watching every attestation.

## Self-Building Bootstrap

The recursive challenge: how does rakia build itself when rakia IS the build system?

**Resolution:** Same as any self-hosting compiler. A known-good version of rakia (the "bootstrap" binary) builds the next version. The bootstrap binary is itself attested and content-addressed. The chain of attestations back to the first manually-built rakia is the provenance trail.

This is not different from how GCC builds GCC, or how Nix builds Nix. The difference is that the attestation chain is protocol-legible — anyone can trace it, not just compiler engineers.

## Prerequisites

- Stage 2 fully operational (diverse peer builds, threshold attestation, builder reputation)
- Elohim agent layer functional (observer/discerner/narrator postures)
- Governance gateway integrated with reach-elevation proposals
- Build graph rendered as navigable content in elohim-app
- Stewardship economics operational (shefa pillar)

## Sprint Sketch (to be decomposed when Stage 2 nears completion)

1. **Coordinator function** — replace Jenkins scheduling with governance-aware build coordination
2. **Economic integration** — build compute as stewarded resource, contributor recognition
3. **App integration** — build graph as navigable content in lamad pillar
4. **Elohim audit layer** — agent observers on build attestation stream
5. **Self-hosting** — rakia builds rakia, bootstrap chain established
6. **Jenkins decommission** — final migration, removal of all Jenkinsfiles

## The Seven Verbs in Full Realization

At Stage 3, the seven-verb pipeline is no longer a metaphor — it's the literal build lifecycle:

| Verb | Stage 3 realization |
|---|---|
| **CLAIM** | Manifest ContentNode published to DHT declares what will be produced |
| **ENCOUNTER** | Commit triggers manifest change, peers discover via feed subscription |
| **DEMONSTRATE** | Diverse peers execute the build, produce artifacts with CIDs |
| **WITNESS** | Peers attest build outputs, elohim agents audit attestations |
| **BECOME** | Artifact promoted through reach levels via governance proposal |
| **SETTLE** | Economic events: compute contributors recognized, stewardship updated |
| **RENEW** | Next commit, next manifest change, the cycle continues |

## Inspirations

- **Nix self-building:** The gold standard for reproducible self-hosting. Nix's content-addressed derivation model is the closest prior art.
- **Guix's "bootstrappable builds" project:** Tracing the trust chain from a minimal bootstrap binary to a full system.
- **Cybersyn (Stafford Beer):** Real-time economic feedback for resource allocation — the shefa dimension of build scheduling.
- **Cathedral and Bazaar (Raymond):** The forest IS the bazaar — many contributors, no single coordinator, quality through diversity of attestation.
