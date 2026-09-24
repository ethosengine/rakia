#!/usr/bin/env node
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { schemaToRust } from '../scripts/lib/schema-to-rust.mjs';

describe('schemaToRust — basic types', () => {
  it('translates a simple object schema with string + integer fields', () => {
    const schema = {
      title: 'Foo',
      type: 'object',
      required: ['name'],
      properties: {
        name: { type: 'string' },
        count: { type: 'integer' },
      },
    };
    const out = schemaToRust(schema);
    assert.match(out, /pub struct Foo \{/);
    assert.match(out, /pub name: String,/);
    assert.match(out, /pub count: Option<i64>,/);
    assert.match(out, /#\[serde\(rename_all = "camelCase"\)\]/);
  });

  it('emits Vec<T> for array properties', () => {
    const schema = {
      title: 'Bar',
      type: 'object',
      properties: {
        tags: { type: 'array', items: { type: 'string' } },
      },
    };
    const out = schemaToRust(schema);
    assert.match(out, /pub tags: Option<Vec<String>>,/);
  });

  it('emits BTreeMap<String, T> for additionalProperties-only objects', () => {
    const schema = {
      title: 'Baz',
      type: 'object',
      properties: {
        targets: {
          type: 'object',
          additionalProperties: { type: 'string' },
        },
      },
    };
    const out = schemaToRust(schema);
    assert.match(out, /pub targets: Option<BTreeMap<String, String>>,/);
  });
});

describe('schemaToRust — nullable types', () => {
  it('emits Option<T> for type: [X, null] even when required', () => {
    const schema = {
      title: 'NullableHolder',
      type: 'object',
      required: ['maybeName'],
      properties: {
        maybeName: { type: ['string', 'null'] },
      },
    };
    const out = schemaToRust(schema);
    assert.match(out, /pub maybe_name: Option<String>,/);
  });

  it('emits Option<T> for type: [null, X] (order-insensitive)', () => {
    const schema = {
      title: 'OrderTest',
      type: 'object',
      properties: {
        thing: { type: ['null', 'integer'] },
      },
    };
    const out = schemaToRust(schema);
    assert.match(out, /pub thing: Option<i64>,/);
  });
});

describe('schemaToRust — $defs and enums', () => {
  it('emits structs from $defs in addition to root', () => {
    const schema = {
      title: 'Plan',
      type: 'object',
      properties: {
        steps: { type: 'array', items: { $ref: '#/$defs/Step' } },
      },
      $defs: {
        Step: {
          type: 'object',
          required: ['name'],
          properties: { name: { type: 'string' } },
        },
      },
    };
    const out = schemaToRust(schema);
    assert.match(out, /pub struct Step \{/);
    assert.match(out, /pub struct Plan \{/);
    assert.match(out, /pub steps: Option<Vec<Step>>,/);
  });

  it('emits Rust enum for string enum properties', () => {
    const schema = {
      title: 'Holder',
      type: 'object',
      required: ['kind'],
      properties: {
        kind: { type: 'string', enum: ['foo-bar', 'baz'] },
      },
    };
    const out = schemaToRust(schema);
    assert.match(out, /pub enum Kind \{/);
    assert.match(out, /#\[serde\(rename = "foo-bar"\)\]\n    FooBar,/);
    assert.match(out, /pub kind: Kind,/);
  });
});

describe('schemaToRust — enum naming', () => {
  it('names a string enum by its title when one is given, leaving the field-name slot free', () => {
    const schema = {
      title: 'Root',
      type: 'object',
      properties: {},
      $defs: {
        gateRun: {
          type: 'object',
          required: ['kind'],
          properties: {
            kind: { type: 'string', title: 'GateRunKind', enum: ['just', 'root-just', 'attested'] },
          },
        },
        affectedReason: {
          type: 'object',
          required: ['kind'],
          properties: {
            kind: { type: 'string', enum: ['changedFile', 'upstreamNode'] },
          },
        },
      },
    };
    const out = schemaToRust(schema);
    assert.match(out, /pub kind: GateRunKind,/);
    assert.match(out, /pub enum GateRunKind \{/);
    assert.match(out, /pub enum Kind \{/, 'the untitled enum still owns the bare field name');
    assert.doesNotMatch(out, /AffectedReasonKind/);
  });
});

describe('schemaToRust — a shared enum registry across schema files', () => {
  it('emits an enum only in the call that allocated it, never again in a later call', () => {
    const enumRegistry = new Map();
    const first = schemaToRust({
      title: 'First', type: 'object', properties: {},
      $defs: { run: { type: 'object', required: ['kind'], properties: { kind: { type: 'string', title: 'RunKind', enum: ['a', 'b'] } } } },
    }, { enumRegistry });
    const second = schemaToRust({
      title: 'Second', type: 'object', properties: {},
      $defs: { reason: { type: 'object', required: ['kind'], properties: { kind: { type: 'string', enum: ['x', 'y'] } } } },
    }, { enumRegistry });
    assert.match(first, /pub enum RunKind \{/);
    assert.doesNotMatch(second, /pub enum RunKind \{/, 'the second file must not re-emit the first file’s enum');
    assert.match(second, /pub enum Kind \{/);
  });
});
