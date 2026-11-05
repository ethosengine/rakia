#!/usr/bin/env node
// release-manifest.schema.json at manifestVersion 2.0: byte CIDs (raw 0x55 + blake3-256 0x1e,
// `bafkr4i…`), no sha256 anywhere, artifact.profile.epoch required. The pattern is a syntactic
// floor; the full decode is the reader's (elohim-address), so the negatives here are the shapes
// the floor itself must refuse.
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';

const here = dirname(fileURLToPath(import.meta.url));
const schema = JSON.parse(readFileSync(resolve(here, '../v1/release-manifest.schema.json'), 'utf8'));
const ajv = new Ajv2020({ allErrors: true, strict: false });
addFormats(ajv);
const validate = ajv.compile(schema);

// Kernel vector: blake3("") as a byte CID. Legacy spellings of the same bytes follow.
const BYTE_CID = 'bafkr4ifpcne3t5pzugtkaqcn5i3nzskjtpfslsnnyejlpte2spfoihzsmi';
const SHA2_RAW_CID = 'bafkreihdwdcefgh4dqkjv67uzcmw7ojee6xedzdetojuzjevtenxquvyku'; // citation class

function artifact(over = {}) {
  return { blobCid: BYTE_CID, bytes: 0, profile: { epoch: 0 }, filename: 'coordinator.bundle', ...over };
}

function manifest(over = {}) {
  return {
    kind: 'release-manifest',
    manifestVersion: '2.0',
    channelId: 'runtime:coordinators:elohim:commons',
    artifactClass: 'coordinator-bundle',
    artifacts: [artifact()],
    appliesTo: {
      roles: {
        lamad: { dnaHash: `uhC0k${'A'.repeat(48)}`, coordinatorWasmHashes: [`uhCok${'B'.repeat(48)}`] },
      },
    },
    envelope: { wireEpochs: [0], lineageParentCid: null, additiveOnly: true },
    provenance: {
      builderAgent: 'agent:test',
      toolchain: 'rustc test',
      buildInfo: {},
      builtFrom: { gitCommit: 'abcdef1' },
    },
    declaredReach: 'commons',
    adoptionDiscipline: { soakSecs: 0, attestationThreshold: 0, canaryOrder: [] },
    ...over,
  };
}

describe('release-manifest 2.0', () => {
  it('accepts a byte-CID artifact with a profile epoch', () => {
    assert.equal(validate(manifest()), true, JSON.stringify(validate.errors));
  });

  it('requires manifestVersion 2.0 (absent or 1.0 is not readable: no dual-read)', () => {
    const absent = manifest();
    delete absent.manifestVersion;
    assert.equal(validate(absent), false);
    assert.equal(validate(manifest({ manifestVersion: '1.0' })), false);
  });

  it('refuses the retired bafkrei (raw + sha2) spelling as a blobCid', () => {
    assert.equal(validate(manifest({ artifacts: [artifact({ blobCid: SHA2_RAW_CID })] })), false);
  });

  it('refuses sha256-/blake3- legacy spellings and bare hex as a blobCid', () => {
    for (const bad of [`sha256-${'ab'.repeat(32)}`, `blake3-${'ab'.repeat(32)}`, 'ab'.repeat(32)]) {
      assert.equal(validate(manifest({ artifacts: [artifact({ blobCid: bad })] })), false, bad);
    }
  });

  it('refuses a malformed byte-CID surface shape (wrong length, uppercase)', () => {
    for (const bad of [BYTE_CID.slice(0, -1), `${BYTE_CID}a`, BYTE_CID.toUpperCase()]) {
      assert.equal(validate(manifest({ artifacts: [artifact({ blobCid: bad })] })), false, bad);
    }
  });

  it('has no sha256 field: an artifact without a profile is refused, and sha256Hex is gone from the schema', () => {
    const noProfile = artifact();
    delete noProfile.profile;
    assert.equal(validate(manifest({ artifacts: [noProfile] })), false);
    assert.equal(validate(manifest({ artifacts: [artifact({ profile: {} })] })), false);
    assert.equal(schema.$defs.sha256Hex, undefined);
    assert.equal(schema.$defs.artifact.properties.sha256, undefined);
    assert.equal(schema.$defs.artifact.required.includes('sha256'), false);
    assert.equal(JSON.stringify(schema).includes('bafkrei]'), false, 'no bafkrei pattern remains');
  });

  it('keeps the artifact byte length', () => {
    const noBytes = artifact();
    delete noBytes.bytes;
    assert.equal(validate(manifest({ artifacts: [noBytes] })), false);
  });

  it('app-bundle artifacts also require a profile', () => {
    const app = manifest({
      artifactClass: 'app-bundle',
      channelId: 'runtime:app-bundle:elohim:commons',
      appliesTo: { apps: { 'lamad-spa': { kinds: ['browser'] } } },
      artifacts: [artifact({ app: 'lamad-spa', kind: 'browser' })],
    });
    assert.equal(validate(app), true, JSON.stringify(validate.errors));
    const noProfile = artifact({ app: 'lamad-spa', kind: 'browser' });
    delete noProfile.profile;
    assert.equal(validate({ ...app, artifacts: [noProfile] }), false);
  });
});
