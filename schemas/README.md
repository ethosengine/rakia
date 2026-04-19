# Rakia Schemas

Rakia-owned JSON Schemas. Build-domain semantics (BuildManifest, BuildPlan,
BuildAttestation) — meaning-defined interpretations of EPR core primitives.
Not protocol-core. Lives here, not in `elohim/sdk/schemas/`.

## Schemas

| Schema | Path | Purpose |
|---|---|---|
| BuildManifest | `v1/build-manifest.schema.json` | Input contract — declares pipeline steps, inputs, outputs, deps |
| BuildPlan | `v1/build-plan.schema.json` | Output contract — what `brit plan` returns |

## Scripts

```bash
pnpm run rakia:codegen:rs          # Generate Rust types from schemas
pnpm run rakia:codegen:rs:verify   # Verify generated_types.rs is up-to-date
pnpm run rakia:schema:validate     # Validate all build-manifest.json files
```

## Codegen output

`elohim/rakia/rakia-core/src/generated_types.rs` — AUTO-GENERATED, do not edit.
All Rust types matching the schemas live there with `Serialize + Deserialize`
derives and `#[serde(rename_all = "camelCase")]` on every struct.

## Schema-as-IoC

Hand-writing Rust types that mirror these schemas is forbidden. The codegen
runs in pre-push and CI; drift fails the build. This is the IoC discipline
that closes every rakia sprint.
