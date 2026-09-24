#!/usr/bin/env node
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';

const here = dirname(fileURLToPath(import.meta.url));
const schema = JSON.parse(readFileSync(resolve(here, '../v1/build-manifest.schema.json'), 'utf8'));
const ajv = new Ajv2020({ allErrors: true, strict: false });
addFormats(ajv);
const validate = ajv.compile(schema);

function manifest(run) {
  return {
    manifestVersion: '1.0',
    pipeline: 'p',
    description: 'd',
    steps: {
      s: {
        description: 's',
        inputs: { sources: ['x'], buildProcess: [] },
        outputs: { artifacts: [], verify: null },
        depends: [],
        executor: { stage: 'S', function: null },
      },
    },
    gate: { projects: { g: { dir: 'x', steps: ['s'], run } } },
  };
}

const attestation = { provider: 'github-checks', repo: 'ethosengine/brit', check: 'Tests pass' };
const cargo = { profile: 'dev', rustflags: '' };
const why = () => JSON.stringify(validate.errors);

describe('gateRun — the three kinds', () => {
  it('accepts just with a recipe', () => {
    assert.equal(validate(manifest({ kind: 'just', recipe: 'gate' })), true, why());
  });
  it('accepts root-just with a cargo contract', () => {
    assert.equal(validate(manifest({ kind: 'root-just', recipe: '_gate-x', cargo: { ...cargo, workspace: 'elohim' } })), true, why());
  });
  it('accepts attested with an attestation and no recipe', () => {
    assert.equal(validate(manifest({ kind: 'attested', attestation })), true, why());
  });
  it('refuses attested without an attestation', () => {
    assert.equal(validate(manifest({ kind: 'attested' })), false);
  });
  it('refuses attested with a recipe or a cargo block', () => {
    assert.equal(validate(manifest({ kind: 'attested', attestation, recipe: 'gate' })), false);
    assert.equal(validate(manifest({ kind: 'attested', attestation, cargo })), false);
  });
  it('refuses just with an attestation', () => {
    assert.equal(validate(manifest({ kind: 'just', recipe: 'gate', attestation })), false);
  });
  it('refuses just without a recipe', () => {
    assert.equal(validate(manifest({ kind: 'just' })), false);
  });
  it('refuses an unknown provider, a malformed repo, and an empty check', () => {
    assert.equal(validate(manifest({ kind: 'attested', attestation: { ...attestation, provider: 'jenkins' } })), false);
    assert.equal(validate(manifest({ kind: 'attested', attestation: { ...attestation, repo: 'brit' } })), false);
    assert.equal(validate(manifest({ kind: 'attested', attestation: { ...attestation, check: '' } })), false);
  });
  it('refuses a fourth attestation field', () => {
    assert.equal(validate(manifest({ kind: 'attested', attestation: { ...attestation, threshold: 2 } })), false);
  });
});

describe('gateCargo.env — the per-project resource cap', () => {
  it('accepts upper-case keys with string values', () => {
    assert.equal(validate(manifest({ kind: 'just', recipe: 'gate', cargo: { ...cargo, env: { CARGO_BUILD_JOBS: '1' } } })), true, why());
  });
  it('refuses lower-case keys and non-string values', () => {
    assert.equal(validate(manifest({ kind: 'just', recipe: 'gate', cargo: { ...cargo, env: { jobs: '1' } } })), false);
    assert.equal(validate(manifest({ kind: 'just', recipe: 'gate', cargo: { ...cargo, env: { CARGO_BUILD_JOBS: 1 } } })), false);
  });
});
