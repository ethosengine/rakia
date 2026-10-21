# Bounded peer-stage executor

`compute-executor` implements the worker's existing `artifact`, `cid`,
`receipt-path`, `run`, and `cleanup` commands. `run` returns a receipt for a
failed test as well as a passing test; failure to admit or supervise a task
returns a nonzero CLI status. Task authority remains in the provider storage
adapter's acceptance and authorize-launch operations. This binary does not
issue grants or sign a provider completion.

Build inside the rakia checkout:

```sh
export RUSTFLAGS=""
export CARGO_TARGET_DIR=/projects/.cargo-target-pool/family/dev/elohim__rakia/dev
export CARGO_REGISTRY_GLOBAL_CREDENTIAL_PROVIDERS=cargo:token
export CARGO_REGISTRIES_ELOHIM_TOKEN=anonymous
cargo build -p rakia-executor
cargo test -p rakia-executor
cargo clippy -p rakia-executor --all-targets -- -D warnings
```

The public Nexus read endpoint advertises `auth-required: true`; Cargo needs
the explicit anonymous read configuration above. Publishing uses the existing
separate credentials. Canonical JSON identity uses the published `elohim-epr`
codec. The published 0.1.0 predates the raw-file CID helper, so the artifact
adapter wraps its streamed SHA-256 with the standard `cid` crate; independent
JavaScript golden vectors check both forms, including JSON null.

Runtime requires Linux, root with SETUID, SETGID, CHOWN, KILL and DAC_OVERRIDE,
finite inherited cgroup-v2 CPU and memory limits, and a real `ark` executable.
The trusted controller needs CHOWN for guest scratch ownership, KILL to stop
guest processes, and DAC_OVERRIDE to traverse and clean guest-owned scratch.
Guest children have zero effective, permitted and ambient capabilities, empty
supplementary groups and `no_new_privs`; the fixture checks both inventory and
execution. The effective ancestor limits
must be no larger than the task's offered bounds. A worker with a larger
ceiling refuses a smaller task; this version does not create child cgroups.
`COMPUTE_RUNTIME_IMAGE` identifies a pinned container image. Without it the
executor's own SHA-256 identifies a household native runtime.

Ark supervises a root-owned controller. Every invocation of the submitted
binary, including `--list`, runs as UID/GID 65534 with no supplementary groups,
no privilege escalation, no core dumps, a scrubbed environment, and a private
scratch HOME/TMPDIR. It retains the host filesystem's ordinary read access and
loopback access. Provider file permissions explicitly grant any additional
writes required by a stage. This is a bounded prebuilt-test runner, not a VM
for hostile mutually distrusting tenants. API credentials never enter guest
environments. Inputs and provider evidence are not guest-writable.

Inventory and successful result lines must exactly equal the declared nonempty
inventory. A common deadline covers inventory and execution. Stream capture
is bounded, process groups and adopted descendants are killed and reaped,
and ark death witnesses accompany the receipt. A kernel-held lock serializes
the runtime's start/recovery/cleanup operations. A durable started marker
prevents a second launch after interruption; recovery waits for the recorded
PID incarnations to stop before sealing interrupted evidence. Completed
receipt replay remains available after artifact and payload expiry.
`run --recover-only` validates the same task/request/grant bindings and returns
the existing receipt or seals the existing started attempt. With neither it
prints JSON `null`; it never admits or launches a guest. The worker uses this
before requesting new execution authority so revocation cannot erase a prior
attempt's evidence.

The schemas under `schemas/` are byte copies of the monorepo authorities at
`elohim/sdk/schemas/v1/compute-{task,receipt}.schema.json`. Refresh these copies
from that authority when the wire contract changes. The test checks exact
mirror fidelity when run inside the monorepo; standalone rakia CI validates
against the committed snapshot.

Run the actual isolation, failure, timeout, output-limit and recovery checks
explicitly on a capable provider host (ordinary CI reports them as ignored):

```sh
COMPUTE_TEST_ARK=/absolute/path/to/ark \
  cargo test -p rakia-executor --test contract -- --ignored --test-threads=1
```

These tests execute a fixture through real ark. They do not claim a live mesh
BDD result or grant round trip; the consuming pipeline proves those separately.
To verify the production capability context as well, compile this test binary
with `cargo test -p rakia-executor --test contract --no-run`, then run its printed
path with `--include-ignored --test-threads=1` through
`setpriv --bounding-set=-all,+setuid,+setgid,+chown,+kill,+dac_override --no-new-privs`.
