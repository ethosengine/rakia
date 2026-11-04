#!/usr/bin/env node
/**
 * Validates all build-manifest.json files in the worktree against
 * elohim/rakia/schemas/v1/build-manifest.schema.json.
 *
 * Exits 0 if all valid, 1 if any invalid (with errors to stderr).
 *
 * Usage: pnpm run rakia:schema:validate
 */
import { readFile, readdir } from 'node:fs/promises';
import { join, resolve, relative, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';

const __dirname = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(__dirname, '../../../../');
const SCHEMA_PATH = resolve(__dirname, '../v1/build-manifest.schema.json');

// `.claude`/`.codex`/`.worktrees` hold transient agent worktrees whose
// checked-out manifests lag the schema — scanning them makes this gate's
// verdict depend on session debris rather than the repo.
const SKIP_DIRS = new Set([
  'node_modules',
  '.git',
  'target',
  'dist',
  'build',
  '.superpowers',
  '.claude',
  '.codex',
  '.worktrees',
]);

async function findManifests(dir, results = []) {
  const entries = await readdir(dir, { withFileTypes: true });
  for (const entry of entries) {
    if (entry.isDirectory()) {
      if (SKIP_DIRS.has(entry.name)) continue;
      await findManifests(join(dir, entry.name), results);
    } else if (entry.name === 'build-manifest.json') {
      results.push(join(dir, entry.name));
    }
  }
  return results;
}

async function main() {
  const schemaText = await readFile(SCHEMA_PATH, 'utf8');
  const schema = JSON.parse(schemaText);

  const ajv = new Ajv2020({ allErrors: true, strict: false });
  addFormats(ajv);
  const validate = ajv.compile(schema);

  const manifests = await findManifests(REPO_ROOT);
  console.log(`Validating ${manifests.length} build-manifest.json file(s) against ${relative(REPO_ROOT, SCHEMA_PATH)}\n`);

  let failures = 0;
  for (const path of manifests) {
    const text = await readFile(path, 'utf8');
    const data = JSON.parse(text);
    const ok = validate(data);
    const rel = relative(REPO_ROOT, path);
    if (ok) {
      console.log(`  PASS  ${rel}`);
    } else {
      console.error(`  FAIL  ${rel}`);
      for (const err of validate.errors || []) {
        console.error(`        ${err.instancePath || '<root>'} ${err.message}`);
      }
      failures++;
    }
  }

  if (failures > 0) {
    console.error(`\n${failures} manifest(s) failed validation.`);
    process.exit(1);
  }
  console.log(`\nAll ${manifests.length} manifest(s) valid.`);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
