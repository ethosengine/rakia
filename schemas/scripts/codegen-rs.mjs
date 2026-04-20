#!/usr/bin/env node
/**
 * Generates Rust types from rakia JSON Schemas.
 *
 * Output: elohim/rakia/rakia-core/src/generated_types.rs
 *
 * Usage:
 *   node codegen-rs.mjs           # Generate
 *   node codegen-rs.mjs --verify  # Compare against on-disk file; exit 1 on drift
 */
import { readFile, writeFile, mkdtemp, rm } from 'node:fs/promises';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { tmpdir } from 'node:os';
import { execFileSync } from 'node:child_process';
import { schemaToRust } from './lib/schema-to-rust.mjs';

const __dirname = dirname(fileURLToPath(import.meta.url));
const SCHEMA_DIR = resolve(__dirname, '../v1');
const OUTPUT_PATH = resolve(__dirname, '../../rakia-core/src/generated_types.rs');

const SCHEMAS = [
  'build-manifest.schema.json',
  'build-plan.schema.json',
];

const VERIFY = process.argv.includes('--verify');

const HEADER = `//! AUTO-GENERATED from elohim/rakia/schemas/v1/.
//! DO NOT EDIT — regenerate with: pnpm run rakia:codegen:rs
//!
//! Source schemas:
${SCHEMAS.map((s) => `//!   - ${s}`).join('\n')}

#![allow(missing_docs)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
`;

async function generate() {
  const enumRegistry = new Map();
  const blocks = [];

  for (const schemaFile of SCHEMAS) {
    const path = join(SCHEMA_DIR, schemaFile);
    const text = await readFile(path, 'utf8');
    const schema = JSON.parse(text);
    blocks.push(`// ${'='.repeat(70)}`);
    blocks.push(`// From: ${schemaFile}`);
    blocks.push(`// ${'='.repeat(70)}`);
    blocks.push(schemaToRust(schema, { enumRegistry }));
  }

  return HEADER + '\n' + blocks.join('\n\n') + '\n';
}

function tryRustfmt(filePath) {
  try {
    execFileSync('rustfmt', ['--edition', '2021', filePath], { stdio: 'pipe' });
  } catch (err) {
    console.error(`Warning: rustfmt failed (${err.message}). Generated file may not match repo formatting.`);
  }
}

async function main() {
  const generated = await generate();

  if (VERIFY) {
    const tmpDir = await mkdtemp(join(tmpdir(), 'rakia-codegen-'));
    const tmpPath = join(tmpDir, 'generated_types.rs');
    await writeFile(tmpPath, generated);
    tryRustfmt(tmpPath);

    let existing;
    try {
      existing = await readFile(OUTPUT_PATH, 'utf8');
    } catch {
      console.error(`FAIL: ${OUTPUT_PATH} does not exist. Run: pnpm run rakia:codegen:rs`);
      process.exit(1);
    }
    const expected = await readFile(tmpPath, 'utf8');
    await rm(tmpDir, { recursive: true });

    if (existing !== expected) {
      console.error(`FAIL: ${OUTPUT_PATH} is stale. Run: pnpm run rakia:codegen:rs`);
      process.exit(1);
    }
    console.log('rakia generated_types.rs is up to date.');
    return;
  }

  await writeFile(OUTPUT_PATH, generated);
  tryRustfmt(OUTPUT_PATH);
  console.log(`Generated: ${OUTPUT_PATH}`);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
